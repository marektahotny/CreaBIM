//! The legend of a services drawing, as the office's ZTI and ÚK sheets
//! carry it beside the plan: the pipes (a sample of each system's line
//! with its name and what it is made of) and the sanitary fixtures (each
//! mark with the fixture, its trap and its valves). It is a schedule
//! view, so it goes on a sheet beside its plan.

use crate::joinerylist::wrap;
use crate::paper::Anchor;
use crate::plan::{Pen, PlanItem, PlanView};
use creabim_core::mep::SystemDef;
use creabim_core::viewmodes::Trade;
use creabim_core::words::tr;
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;

const HEAD: f64 = 3.2;
pub(crate) const TEXT: f64 = 2.2;
pub(crate) const LINE: f64 = 3.6;
/// Where a row's text starts, after its line sample or its mark, mm.
const INDENT: f64 = 26.0;
pub(crate) const SAMPLE: f64 = 20.0;
const WIDTH: f64 = 150.0;
/// The sample's and the words' columns as drawn by default, mm.
pub const COLUMNS: (f64, f64) = (INDENT, WIDTH - INDENT);

/// The systems the model's pipes are in, in the systems' own order, each
/// with the names of the pipe types it is laid in.
pub fn systems(model: &Model) -> Vec<(&'static SystemDef, Vec<String>)> {
    let mut out: Vec<(&'static SystemDef, Vec<String>)> = vec![];
    for s in creabim_core::mep::systems() {
        let mut types: Vec<String> = vec![];
        let mut any = false;
        for e in model.iter() {
            let ElementKind::Pipe(p) = &e.kind else {
                continue;
            };
            // the underfloor heating's own pipes have its own lines
            if p.system != s.code || creabim_core::mep::is_ufh(e) {
                continue;
            }
            any = true;
            let name = creabim_services::pipe_types::by_id(&p.pipe_type)
                .map_or(p.pipe_type.clone(), |t| t.name.clone());
            if !types.contains(&name) {
                types.push(name);
            }
        }
        if any {
            out.push((s, types));
        }
    }
    out
}

/// The equipment of the services: the placed objects of plumbing and of
/// heating and ventilation that are neither sanitary fixtures nor
/// heaters (heat pumps, tanks, boilers, manifolds), each type once with
/// its mark, or how many there are, and its name.
pub fn equipment(model: &Model, trade: Option<Trade>) -> Vec<(String, String)> {
    use creabim_core::objects::{self, ObjectCategory};
    let marks = creabim_core::marks::object_marks(model);
    // (type, its mark as the plan shows it, how many): a mark typed on
    // a placed object wins over its type's, as its tag shows (George
    // 2026-11-29: a mark retyped in the plan follows into the legend)
    let mut found: Vec<(ElementId, Option<String>, usize)> = vec![];
    for e in model.iter() {
        if !matches!(e.kind, ElementKind::Object(_)) {
            continue;
        }
        let Some(r) = &e.of_type else { continue };
        let Some(t) = objects::type_of_id(model, r.id) else {
            continue;
        };
        let shown = matches!(
            (t.category, trade),
            (ObjectCategory::Plumbing | ObjectCategory::Hvac, None)
                | (ObjectCategory::Plumbing, Some(Trade::Plumbing))
                | (
                    ObjectCategory::Hvac,
                    Some(Trade::Heating | Trade::Ventilation)
                )
        );
        if !shown {
            continue;
        }
        // a trade's legend lists its own units only: the room heat
        // recovery units the VZT's, no heat pump or manifold there
        // (George 2026-12-06: room units only in VZT and ASR)
        let room_hrv = creabim_core::viewmodes::is_room_hrv(t);
        match trade {
            Some(Trade::Ventilation) if !Trade::Ventilation.owns(model, e) => continue,
            Some(Trade::Heating | Trade::Plumbing) if room_hrv => continue,
            _ => {}
        }
        let family = creabim_core::fixture::family_of(model, e);
        if family.is_some_and(|f| !creabim_core::fixture::is_manifold(f)) {
            continue;
        }
        let mark = creabim_core::marks::manual(e)
            .map(str::to_string)
            .or_else(|| marks.get(&r.id).filter(|m| !m.is_empty()).cloned());
        match found.iter_mut().find(|f| f.0 == r.id && f.1 == mark) {
            Some(f) => f.2 += 1,
            None => found.push((r.id, mark, 1)),
        }
    }
    let mut out: Vec<(String, String)> = found
        .into_iter()
        .flat_map(|(id, mark, n)| {
            let name = model.get(id).map(|t| t.name.clone()).unwrap_or_default();
            let lead = mark.unwrap_or_else(|| format!("{n}x"));
            // a heat source or cylinder: its output and basic data from
            // the maker's sheet under it (George 2026-11-29)
            let data = objects::type_of_id(model, id)
                .and_then(|t| t.catalogue.as_deref())
                .and_then(creabim_core::catalogue::heat::of_key)
                .map(|(k, size)| {
                    let u = creabim_core::catalogue::heat::describe(k, size);
                    creabim_core::catalogue::heat::legend_params(&u)
                })
                .unwrap_or_default();
            // a manifold: the side its supply and return come in on
            // (George 2026-11-30)
            let mut data = data;
            if let Some(key) = objects::type_of_id(model, id)
                .and_then(|t| t.catalogue.as_deref())
                .filter(|k| k.contains("ufh-manifold-"))
            {
                data.push((
                    creabim_core::words::tr("supply and return"),
                    creabim_core::words::tr(if key.ends_with("-right") {
                        "on the right, as one faces it"
                    } else {
                        "on the left, as one faces it"
                    }),
                ));
            }
            std::iter::once((lead, name)).chain(
                data.into_iter()
                    .map(|(k, v)| (String::new(), format!("– {k}: {v}"))),
            )
        })
        .collect();
    // how a radiator's label reads, after the office's sample (George
    // 2026-11-29): a code like the first in the drawing, and under it
    // what each of its parts is; then each valve type the same way
    if matches!(trade, None | Some(Trade::Heating)) {
        use creabim_core::catalogue::radiators::Heater;
        // one line for each range drawn, the first radiator's code
        let mut panel: Vec<(u16, String)> = vec![];
        let mut towel: Vec<(u16, String)> = vec![];
        let mut first_w: Option<f64> = None;
        let mut valves: Vec<(String, &'static str, String)> = vec![];
        for e in model.iter() {
            let Some(h) = creabim_core::objects::type_of(model, e)
                .and_then(|t| t.catalogue.as_deref())
                .and_then(Heater::of_key)
            else {
                continue;
            };
            if first_w.is_none() {
                first_w = crate::annotate::radiator_output_w(model, e.id);
            }
            let code = crate::annotate::radiator_code(&h);
            match h {
                Heater::Panel(p) => {
                    if !panel.iter().any(|x| x.0 == p.range) {
                        panel.push((p.range, code));
                    }
                }
                Heater::Towel(t) => {
                    if !towel.iter().any(|x| x.0 == t.range) {
                        towel.push((t.range, code));
                    }
                }
            };
            for (mark, dn, product, preset) in crate::annotate::radiator_valves(model, e) {
                let Some(h) = product else { continue };
                if valves
                    .iter()
                    .any(|v| v.0.starts_with(crate::annotate::valve_short(h)))
                {
                    continue;
                }
                let dn = h.size_for(dn).dn;
                let short = crate::annotate::valve_short(h);
                let example = match (mark, preset) {
                    ("TRV", Some(p)) => format!("{short}/{dn}/{}", p.replace('.', ",")),
                    _ => format!("{short}/{dn}"),
                };
                valves.push((example, mark, h.name.to_string()));
            }
        }
        if let Some(w) = first_w {
            out.push((
                format!("{w:.0} W"),
                "výpočtový tepelný výkon vykurovacieho telesa".into(),
            ));
        }
        let mut block = |code: String, title: String, parts: &[&str]| {
            out.push((code, title));
            for p in parts {
                out.push((String::new(), format!("– {p}")));
            }
        };
        for (range, c) in panel {
            let r = &creabim_core::catalogue::radiators::ranges()[range as usize];
            let connection = format!(
                "spôsob pripojenia vykurovacieho telesa – {}",
                if r.connection.is_empty() {
                    r.mark.as_str()
                } else {
                    r.connection.as_str()
                }
            );
            block(
                c,
                format!("doskové vykurovacie teleso {} {}", r.maker, r.name),
                &[
                    "počet základných vykurovacích plôch",
                    "počet prídavných vykurovacích plôch",
                    &connection,
                    "výška vykurovacieho telesa (cm)",
                    "dĺžka vykurovacieho telesa (cm)",
                ],
            );
        }
        for (range, c) in towel {
            let r = &creabim_core::catalogue::towels::ranges()[range as usize];
            // the built-in KORALUX as the office's sample has it
            let (title, kind) = if range == 0 {
                (
                    "rúrkové vykurovacie teleso KORADO KORALUX".to_string(),
                    "typ vykurovacieho telesa – KORALUX LINEAR CLASSIC-M".to_string(),
                )
            } else {
                (
                    format!("rúrkové vykurovacie teleso {} {}", r.maker, r.name),
                    format!("typ vykurovacieho telesa – {}", r.name),
                )
            };
            block(
                c,
                title,
                &[
                    &kind,
                    "výška vykurovacieho telesa (cm)",
                    "šírka vykurovacieho telesa (cm)",
                ],
            );
        }
        valves.sort_by_key(|v| v.1 != "TRV");
        for (example, mark, name) in valves {
            let mut parts = vec!["dimenzia tvarovky – DN (mm)"];
            if mark == "TRV" || example.matches('/').count() > 1 {
                parts.push("nastavenie ventilu");
            }
            block(example, name, &parts);
        }
    }
    out
}

/// A site object's row of the site plan's legend.
pub struct SiteRow {
    pub symbol: Vec<creabim_core::objects::SymbolItem>,
    pub line: String,
    /// Its network's colour, as the plan draws it.
    pub rgb: Option<[f32; 3]>,
    /// Its line, paper mm: heavy where proposed, thin where existing.
    pub weight: f64,
}

/// The parts of a radiator's or a valve's code a legend explains, as
/// byte ranges: split at `/` and spaces, and a radiator's `21VK` into
/// its digits and letters.
pub fn code_parts(code: &str) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut start = 0;
    for (i, c) in code.char_indices().chain([(code.len(), '/')]) {
        if c != '/' && c != ' ' {
            continue;
        }
        if i > start {
            let seg = &code[start..i];
            let digits = seg.chars().take_while(|c| c.is_ascii_digit()).count();
            if digits > 0
                && digits < seg.len()
                && seg[digits..].chars().all(|c| c.is_ascii_uppercase())
            {
                out.extend((0..digits).map(|d| (start + d, start + d + 1)));
                out.push((start + digits, i));
            } else {
                out.push((start, i));
            }
        }
        start = i + 1;
    }
    out
}

/// The site plan's objects with a legend line of their own (see
/// [`creabim_core::catalogue::site::legend`]), each type once, proposed
/// and existing apart: its plan symbol and the line.
pub fn site_objects(model: &Model) -> Vec<SiteRow> {
    let has_site_plan = model
        .iter()
        .any(|w| matches!(&w.kind, ElementKind::View(v) if v.graphics.range.is_site()));
    let mut seen: Vec<(&str, bool)> = vec![];
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        // only what a site plan shows (its properties may leave it out)
        let in_site_plan = model.iter().any(|w| {
            matches!(&w.kind, ElementKind::View(v) if v.graphics.range.is_site()
                && matches!(v.kind, creabim_core::ViewKind::Plan { .. }))
                && crate::siteobjects::shown(model, e, w.id)
        });
        if has_site_plan && !in_site_plan {
            continue;
        }
        let Some(t) = creabim_core::objects::type_of(model, e) else {
            continue;
        };
        let Some(key) = t.catalogue.as_deref() else {
            continue;
        };
        let line = if o.existing {
            creabim_core::catalogue::site::legend_existing(key)
        } else {
            creabim_core::catalogue::site::legend(key)
        };
        let Some(line) = line else {
            continue;
        };
        if seen.contains(&(key, o.existing)) {
            continue;
        }
        seen.push((key, o.existing));
        // its abbreviation in the plan ahead of what it is (George
        // 2026-12-03: "tie oznacenia ako V.Š. chcem aj v legende")
        let line = match crate::siteobjects::abbreviation(model, e) {
            Some(a) => format!("{a} – {}", tr(&line)),
            None => tr(&line),
        };
        out.push(SiteRow {
            symbol: t.plan_symbol(),
            line,
            rgb: crate::siteobjects::network(model, e).map(|k| k.rgb()),
            weight: crate::siteobjects::weight(e),
        });
    }
    out
}

/// The trade the legend drawn as `view` is for; none is for all of them.
pub fn trade_of(model: &Model, view: ElementId) -> Option<Trade> {
    match model.get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => v.trade,
        _ => None,
    }
}

/// A row of the electrical legend: a type of device with its plan symbol.
pub struct DeviceRow {
    /// How many there are.
    pub count: usize,
    /// "Socket - Single socket".
    pub name: String,
    /// The type's plan symbol as strokes, metres, the wall along x at
    /// y = 0.
    pub symbol: Vec<(DVec2, DVec2)>,
}

/// The electrical devices, each type once, with its symbol as the plans
/// draw it.
pub fn devices(model: &Model) -> Vec<DeviceRow> {
    use creabim_core::electrical as el;
    let mut found: Vec<(el::DeviceKind, String, DeviceRow)> = vec![];
    for (e, _, kind) in el::devices(model) {
        // a fan on its duct: its kind's name and symbol
        let fan = match &e.kind {
            creabim_core::ElementKind::Valve(v) => Some(v.kind.as_str()),
            _ => None,
        };
        let name = match fan {
            Some(k) => {
                creabim_core::mep::valve_kind(k).map_or(k.to_string(), |v| v.name.to_string())
            }
            None => e
                .of_type
                .as_ref()
                .and_then(|r| model.get(r.id))
                .map_or(e.name.clone(), |t| t.name.clone()),
        };
        if let Some(d) = found.iter_mut().find(|d| d.0 == kind && d.1 == name) {
            d.2.count += 1;
            continue;
        }
        let mut symbol = vec![];
        if let Some(k) = fan {
            let s = crate::valves::symbol(k, DVec2::new(0.0, -0.15), DVec2::X, 0.15);
            symbol.extend(s.segs.iter().map(|[a, b]| (*a, *b)));
            for (o, r) in s.circles {
                let n = 24;
                for i in 0..n {
                    let a = std::f64::consts::TAU * i as f64 / n as f64;
                    let b = std::f64::consts::TAU * (i + 1) as f64 / n as f64;
                    symbol.push((o + DVec2::from_angle(a) * r, o + DVec2::from_angle(b) * r));
                }
            }
        }
        for s in creabim_core::objects::type_of(model, e)
            .map(|t| t.plan_symbol())
            .unwrap_or_default()
        {
            symbol.extend(s.segments());
        }
        let row = DeviceRow {
            count: 1,
            name: format!("{} - {}", tr(kind.label()), tr(&name)),
            symbol,
        };
        found.push((kind, name, row));
    }
    found.sort_by_key(|d| d.0 as u8);
    let mut out: Vec<DeviceRow> = found.into_iter().map(|d| d.2).collect();
    // the main earthing terminal and the bonding conductors (George
    // 2026-12-18)
    let terminals = creabim_services::bonding::terminals(model);
    if let Some(t) = terminals.first() {
        out.push(DeviceRow {
            count: terminals.len(),
            name: format!("HUS - {}", tr("Main earthing terminal")),
            symbol: creabim_core::objects::type_of(model, t)
                .map(|t| t.plan_symbol())
                .unwrap_or_default()
                .iter()
                .flat_map(|s| s.segments())
                .collect(),
        });
    }
    let bonds = creabim_services::bonding::all(model);
    if !bonds.is_empty() {
        out.push(DeviceRow {
            count: bonds.len(),
            name: tr("Protective bonding conductor, CY (green-yellow), dashed"),
            symbol: vec![
                (DVec2::new(-0.3, -0.1), DVec2::new(-0.12, -0.1)),
                (DVec2::new(-0.06, -0.1), DVec2::new(0.12, -0.1)),
                (DVec2::new(0.18, -0.1), DVec2::new(0.3, -0.1)),
            ],
        });
    }
    out
}

/// The paper scale of a legend's symbols, mm to a metre: as a 1:50 plan
/// draws them.
const SYMBOL_SCALE: f64 = 20.0;
/// The room a symbol has in its row, mm.
const SYMBOL_BOX: DVec2 = DVec2::new(INDENT - 6.0, 9.0);

/// A device's symbol's bounds and its paper scale, mm to a metre: the
/// plans' scale unless it has to shrink into `SYMBOL_BOX`.
fn symbol_fit(row: &DeviceRow) -> Option<(DVec2, DVec2, f64)> {
    let first = row.symbol.first()?;
    let (lo, hi) = row
        .symbol
        .iter()
        .flat_map(|(a, b)| [*a, *b])
        .fold((first.0, first.0), |(lo, hi), p| (lo.min(p), hi.max(p)));
    let size = (hi - lo).max(DVec2::splat(1e-6));
    let k = SYMBOL_SCALE
        .min(SYMBOL_BOX.x / size.x)
        .min(SYMBOL_BOX.y / size.y);
    Some((lo, hi, k))
}

/// How tall a device's symbol is drawn, mm.
fn symbol_height(row: &DeviceRow) -> f64 {
    symbol_fit(row).map_or(0.0, |(lo, hi, k)| (hi.y - lo.y) * k)
}

/// A device's symbol about `centre`.
fn device_symbol(items: &mut Vec<PlanItem>, id: ElementId, row: &DeviceRow, centre: DVec2) {
    let Some((lo, hi, k)) = symbol_fit(row) else {
        return;
    };
    let mid = (lo + hi) / 2.0;
    for (a, b) in &row.symbol {
        items.push(PlanItem::Line {
            id,
            pen: crate::plan::Pen::Projection,
            a: centre + (*a - mid) * k,
            b: centre + (*b - mid) * k,
        });
    }
}

/// The notes of the legend drawn as `view`: its own, a line each, else
/// the usual ones of the trades the model has pipes of.
pub fn notes(model: &Model, view: ElementId) -> Vec<String> {
    // its own, less those switched off (all off: none, not the usual)
    if let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) {
        if !v.notes.trim().is_empty() {
            return v
                .notes
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !v.notes_off.iter().any(|o| o.trim() == *l))
                .map(str::to_string)
                .collect();
        }
    }
    // the site plan's legend: its own notes, not the trades'
    if matches!(model.get(view).map(|e| &e.kind),
        Some(ElementKind::View(v)) if crate::ztisite::is_legend(v))
    {
        return crate::ztisite::notes();
    }
    if matches!(model.get(view).map(|e| &e.kind),
        Some(ElementKind::View(v)) if v.site_legend)
    {
        return site_notes(model);
    }
    let trade = trade_of(model, view);
    // the VZT drawing's: the office's closing words (George 2026-12-14)
    if trade == Some(Trade::Ventilation) {
        return crate::vztlegend::notes();
    }
    if trade.is_some_and(|t| t != Trade::Plumbing && t != Trade::Heating) {
        return vec![];
    }
    let has = |codes: &[&str]| {
        model.iter().any(|e| {
            matches!(&e.kind, ElementKind::Pipe(p) if codes.contains(&p.system.as_str()))
                && !creabim_core::mep::is_ufh(e)
        })
    };
    let mut out = vec![];
    if has(&["SV", "TV", "CTV"]) {
        out.push(tr(
            "Insulate the water pipes with foamed polyethylene insulation of the prescribed thickness.",
        ));
    }
    if model
        .iter()
        .any(|e| matches!(e.kind, ElementKind::Pipe(_)) && !creabim_core::mep::is_ufh(e))
    {
        out.push(tr(
            "Where pipes in the floor pass through masonry, lay them in a sleeve.",
        ));
        out.push(tr(
            "Before the works, check the position and depth of the existing public mains and adapt the laying of the services to them on site.",
        ));
    }
    out
}

/// A sample of a system's line from `a`, `len` long: its dashes as thin
/// strips in its colour.
fn sample(items: &mut Vec<PlanItem>, id: ElementId, s: &SystemDef, a: DVec2, len: f64) {
    let rgb = [
        ((s.color >> 16) & 0xff) as f32 / 255.0,
        ((s.color >> 8) & 0xff) as f32 / 255.0,
        (s.color & 0xff) as f32 / 255.0,
    ];
    let half = crate::looks::PIPE_LINE / 2.0;
    let mut strip = |x0: f64, x1: f64| {
        items.push(PlanItem::Shade {
            id,
            points: vec![
                a + DVec2::new(x0, -half),
                a + DVec2::new(x1, -half),
                a + DVec2::new(x1, half),
                a + DVec2::new(x0, half),
            ],
            rgb,
        })
    };
    let Some(dashes) = s.dashes().filter(|d| d.iter().sum::<f64>() > 0.0) else {
        strip(0.0, len);
        return;
    };
    let (mut x, mut i) = (0.0, 0);
    while x < len {
        let d = dashes[i % dashes.len()];
        if i % 2 == 0 {
            // a dash of nothing is a dot
            strip(x, (x + d.max(2.0 * half)).min(len));
        }
        x += d;
        i += 1;
    }
}

/// A sample of a duct `len` long from `a`, as the VZT drawing shows it:
/// its outline in its system's colour washed lightly, or with `insulated`
/// the insulation's dashed outline round it.
fn duct_sample(
    items: &mut Vec<PlanItem>,
    id: ElementId,
    s: &SystemDef,
    a: DVec2,
    len: f64,
    insulated: bool,
) {
    let rgb = [
        ((s.color >> 16) & 0xff) as f32 / 255.0,
        ((s.color >> 8) & 0xff) as f32 / 255.0,
        (s.color & 0xff) as f32 / 255.0,
    ];
    let half = if insulated { 0.9 } else { 1.4 };
    let box_ = |h: f64| {
        vec![
            a + DVec2::new(0.0, -h),
            a + DVec2::new(len, -h),
            a + DVec2::new(len, h),
            a + DVec2::new(0.0, h),
            a + DVec2::new(0.0, -h),
        ]
    };
    items.push(PlanItem::Tint {
        id,
        points: box_(half)[..4].to_vec(),
        rgb,
    });
    items.push(PlanItem::Curve {
        id,
        points: box_(half),
        rgb,
        dashed: false,
        width: 0.0,
    });
    if insulated {
        items.push(PlanItem::Curve {
            id,
            points: box_(1.6),
            rgb,
            dashed: true,
            width: 0.0,
        });
    }
}

/// The utility networks drawn in the model, each kind, state and note
/// once, in the order of their kinds and states.
pub fn networks(model: &Model) -> Vec<creabim_core::utility::UtilityLine> {
    use creabim_core::utility::{NetKind, NetState};
    let mut out: Vec<creabim_core::utility::UtilityLine> = vec![];
    for e in model.iter() {
        // a network sketched, or the pipes laid in the ground the site
        // plan draws as one (the proposed water service pipe)
        let n = match &e.kind {
            ElementKind::Sketch(sk) => sk.net.clone(),
            ElementKind::Pipe(_) => crate::netlines::ground_net(model, e.id),
            _ => None,
        };
        if let Some(n) = n {
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    let rank = |k: NetKind| NetKind::ALL.iter().position(|x| *x == k).unwrap_or(99);
    let st = |k: NetState| NetState::ALL.iter().position(|x| *x == k).unwrap_or(99);
    out.sort_by(|a, b| {
        (rank(a.kind), st(a.state), &a.note).cmp(&(rank(b.kind), st(b.state), &b.note))
    });
    out
}

/// A network's row in the legend `view`: the designer's own words where
/// given there ("SO 02 Vodovodná prípojka"), else the usual
/// "Navrhovaná - vodovod pitný PE 100 32x3".
pub fn net_text(model: &Model, view: ElementId, n: &creabim_core::utility::UtilityLine) -> String {
    match model.get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => v
            .row_texts
            .get(&n.key())
            .map(|t| t.trim())
            .filter(|t| !t.is_empty())
            .map_or_else(|| n.legend(), str::to_string),
        _ => n.legend(),
    }
}

/// A sample of a network's line from `a`, `len` long: its pattern (dash,
/// gap, …; a dash of nothing a dot) in its colour and weight, crossed
/// when cancelled.
pub(crate) fn net_sample(
    items: &mut Vec<PlanItem>,
    id: ElementId,
    n: &creabim_core::utility::UtilityLine,
    a: DVec2,
    len: f64,
) {
    // as on the plan, at paper size: dashes, its symbol, crossed if to go
    let strokes = crate::netlines::run(n, a, a + DVec2::X * len, 1.0, true);
    items.extend(crate::netlines::paper_items(
        id,
        strokes,
        n.kind.rgb(),
        n.weight(),
    ));
}

/// The site plan's own symbols placed in the model (hydrants, manholes,
/// the entrances…), each once, in the order of the tables.
pub fn site_marks(model: &Model) -> Vec<creabim_core::utility::SiteMark> {
    use creabim_core::utility::SiteMark;
    let used: Vec<SiteMark> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Sketch(sk) => sk.mark,
            _ => None,
        })
        .collect();
    SiteMark::ALL
        .into_iter()
        .filter(|m| used.contains(m))
        .collect()
}

/// How tall a site object's symbol is in the legend, mm.
pub(crate) fn symbol_tall(row: &SiteRow) -> f64 {
    symbol_height(&strokes_of(row))
}

fn strokes_of(row: &SiteRow) -> DeviceRow {
    DeviceRow {
        count: 1,
        name: String::new(),
        symbol: row.symbol.iter().flat_map(|s| s.segments()).collect(),
    }
}

/// A site object's plan symbol in the samples' column, its middle at
/// `mid_y`, in its network's colour and weight.
pub(crate) fn site_symbol(items: &mut Vec<PlanItem>, view: ElementId, site: &SiteRow, mid_y: f64) {
    let SiteRow {
        symbol,
        rgb: net_rgb,
        weight,
        ..
    } = site;
    let row = strokes_of(site);
    if let Some((lo, hi, k)) = symbol_fit(&row) {
        let mid = (lo + hi) / 2.0;
        let centre = DVec2::new(SYMBOL_BOX.x / 2.0, mid_y);
        let at = |p: DVec2| centre + (p - mid) * k;
        for s in symbol {
            match s {
                creabim_core::objects::SymbolItem::Net {
                    points,
                    code,
                    dashed,
                } => {
                    // in its network's colour and weight, as the plan
                    // draws it (George 2026-11-29)
                    let rgb = net_rgb
                        .or_else(|| creabim_core::utility::NetKind::of_code(code).map(|n| n.rgb()))
                        .unwrap_or([0.3, 0.3, 0.3]);
                    let mut points: Vec<_> = points.iter().map(|p| at(*p)).collect();
                    points.extend(points.first().copied());
                    let pieces = if *dashed {
                        crate::siteobjects::dash(&points, 2.0, 1.0)
                    } else {
                        vec![points]
                    };
                    let strokes = pieces
                        .into_iter()
                        .map(crate::netlines::Stroke::Line)
                        .collect();
                    items.extend(crate::netlines::paper_items(view, strokes, rgb, *weight));
                }
                creabim_core::objects::SymbolItem::Text { at: p, text: t } => {
                    let rgb = net_rgb.or_else(|| {
                        symbol.iter().find_map(|s| match s {
                            creabim_core::objects::SymbolItem::Net { code, .. } => {
                                creabim_core::utility::NetKind::of_code(code).map(|n| n.rgb())
                            }
                            _ => None,
                        })
                    });
                    items.push(PlanItem::Text {
                        id: view,
                        at: at(*p),
                        text: t.clone(),
                        size: TEXT,
                        align: Anchor::Start,
                        mm: 1.0,
                        rgb,
                        bold: false,
                    });
                }
                other => {
                    let strokes = other
                        .segments()
                        .into_iter()
                        .map(|(a, b)| crate::netlines::Stroke::Line(vec![at(a), at(b)]))
                        .collect();
                    let rgb = net_rgb.unwrap_or([0.0, 0.0, 0.0]);
                    items.extend(crate::netlines::paper_items(view, strokes, rgb, *weight));
                }
            }
        }
    }
}

/// The row of a point symbol of the site plan; the next row's top.
pub(crate) fn mark_row(
    items: &mut Vec<PlanItem>,
    view: ElementId,
    m: creabim_core::utility::SiteMark,
    y: f64,
    ind: f64,
    tw: f64,
) -> f64 {
    let x = SYMBOL_BOX.x / 2.0;
    row(items, view, y, ind, tw, &m.legend(), 4.0, |items, a| {
        let strokes = crate::netlines::mark(m, a + DVec2::X * x, DVec2::Y, 1.0);
        items.extend(crate::netlines::paper_items(view, strokes, m.rgb(), 0.25));
    })
}

/// The legend as a drawing in paper millimetres, its top left corner at
/// the origin.
pub fn drawing(view: ElementId, title: &str, model: &Model) -> PlanView {
    // the columns' widths as set on the sheet
    let (ind, tw) = crate::schedule::legend_columns(model, view, INDENT, WIDTH - INDENT);
    let mut items = vec![];
    let text = |items: &mut Vec<PlanItem>, at: DVec2, t: &str, size: f64, rgb| {
        items.push(PlanItem::Text {
            id: view,
            at,
            text: t.to_string(),
            size,
            align: Anchor::Start,
            mm: 1.0,
            rgb,
            bold: false,
        })
    };
    text(&mut items, DVec2::new(0.0, 5.0), title, 5.0, None);
    let mut y = -2.0;
    let trade = trade_of(model, view);
    // the site plan's legend: its networks alone
    let site = matches!(model.get(view).map(|e| &e.kind),
        Some(ElementKind::View(v)) if v.site_legend);
    // the plumbing's own site plan: the office's ZTI-01 (George
    // 2026-12-30)
    let zti = site && trade == Some(Trade::Plumbing);
    let of = |t: Trade| !site && trade.is_none_or(|x| x == t);
    let mut systems = systems(model);
    systems.retain(|(s, _)| trade.is_none_or(|t| t.shows(s.kind)));
    // the site plan draws no pipes of the house, only the networks
    // (George 2026-12-03)
    if site {
        systems.clear();
    }
    // a VZT legend opens with the symbols drawn, as the office's
    // "LEGENDA VZDUCHOTECHNIKY" (George 2026-12-14)
    let vzt = !site && trade == Some(Trade::Ventilation);
    let y_symbols = y;
    if vzt {
        y = crate::vztlegend::draw_symbols(&mut items, view, model, y, ind, tw);
    }
    let vzt_symbols = y != y_symbols;
    if !systems.is_empty() {
        text(
            &mut items,
            DVec2::new(0.0, y - HEAD / 2.0),
            &tr("PIPES"),
            HEAD,
            None,
        );
        y -= HEAD + 3.0;
        for (s, types) in &systems {
            if s.kind.is_air() {
                duct_sample(
                    &mut items,
                    view,
                    s,
                    DVec2::new(0.0, y - LINE / 2.0),
                    SAMPLE,
                    false,
                );
            } else {
                sample(&mut items, view, s, DVec2::new(0.0, y - LINE / 2.0), SAMPLE);
            }
            let name = format!("{} - {}", tr(s.name), types.join(", "));
            for l in wrap(&name, tw, TEXT) {
                text(&mut items, DVec2::new(ind, y - LINE / 2.0), &l, TEXT, None);
                y -= LINE;
            }
            y -= 1.0;
        }
        // a duct's insulation, as the drawing marks it
        let insulated = systems.iter().find(|(s, _)| {
            s.kind.is_air()
                && model.iter().any(|e| {
                    matches!(&e.kind, ElementKind::Pipe(p)
                        if p.system == s.code && p.insulation_mm > 0.0)
                })
        });
        if let Some((s, _)) = insulated {
            duct_sample(
                &mut items,
                view,
                s,
                DVec2::new(0.0, y - LINE / 2.0),
                SAMPLE,
                true,
            );
            for l in wrap(
                &tr("duct insulation (thickness at the duct's size)"),
                tw,
                TEXT,
            ) {
                text(&mut items, DVec2::new(ind, y - LINE / 2.0), &l, TEXT, None);
                y -= LINE;
            }
            y -= 1.0;
        }
        y -= 3.0;
    }
    // what the VZT plan's labels mean ("OS 2800 NP", "+90 m3/h")
    let y_words = y;
    if vzt {
        y = crate::vztlegend::draw_abbreviations(&mut items, view, model, y, ind + tw);
    }
    let vzt_words = y != y_words;
    // a simple ventilation's machines and equipment in the legend itself
    let vzt_list = if vzt && crate::vztlegend::list_in_legend(model, view) {
        crate::vztlegend::equipment_list(model)
    } else {
        vec![]
    };
    // the site plan's own lines: the building, its roof, the map's
    // layers, the paving and planting, the spot heights and coordinates
    if zti {
        y = crate::ztisite::rows(model, view, &mut items, y, ind, tw);
    } else if site {
        y = site_rows(model, view, &mut items, y, ind, tw);
    }
    // the utility networks of the site: drawn in the site plan alone, so
    // in its legend alone, never in a storey's ZTI legend (George
    // 2026-12-01)
    let nets = if site && !zti {
        networks(model)
    } else {
        vec![]
    };
    if !nets.is_empty() {
        text(
            &mut items,
            DVec2::new(0.0, y - HEAD / 2.0),
            &tr("UTILITY NETWORKS"),
            HEAD,
            None,
        );
        y -= HEAD + 3.0;
        for n in &nets {
            net_sample(&mut items, view, n, DVec2::new(0.0, y - LINE / 2.0), SAMPLE);
            for l in wrap(&net_text(model, view, n), tw, TEXT) {
                text(&mut items, DVec2::new(ind, y - LINE / 2.0), &l, TEXT, None);
                y -= LINE;
            }
            y -= 1.0;
        }
        y -= 3.0;
    }
    // the site plan's own symbols placed: each drawn and named
    let marks = if site && !zti {
        site_marks(model)
    } else {
        vec![]
    };
    if !marks.is_empty() {
        text(
            &mut items,
            DVec2::new(0.0, y - HEAD / 2.0),
            &tr("SITE SYMBOLS"),
            HEAD,
            None,
        );
        y -= HEAD + 3.0;
        for m in &marks {
            y = mark_row(&mut items, view, *m, y, ind, tw);
        }
        y -= 3.0;
    }
    // the site plan's objects that have their own mark: a water meter
    // shaft, a pumping shaft
    let marked = if site && !zti {
        site_objects(model)
    } else {
        vec![]
    };
    for row in &marked {
        let lines = wrap(&row.line, tw, TEXT);
        let words = lines.len() as f64 * LINE;
        let tall = words.max(symbol_tall(row));
        site_symbol(&mut items, view, row, y - tall / 2.0);
        let mut ty = y - (tall - words) / 2.0;
        for l in lines {
            text(&mut items, DVec2::new(ind, ty - LINE / 2.0), &l, TEXT, None);
            ty -= LINE;
        }
        y -= tall + 1.5;
    }
    if !marked.is_empty() {
        y -= 3.0;
    }
    let heated = model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.ufh.is_some()))
        && of(Trade::Heating);
    if heated {
        text(
            &mut items,
            DVec2::new(0.0, y - HEAD / 2.0),
            &tr("UNDERFLOOR HEATING"),
            HEAD,
            None,
        );
        y -= HEAD + 3.0;
        use creabim_services::floorheat;
        let set: floorheat::Settings =
            creabim_core::results::settings_of(model, "floorheat").unwrap_or_default();
        let pipe = floorheat::model_pipe(model, &set).segment.replace(' ', "");
        // with their temperatures, as the office's legend has them
        // (George 2026-11-29)
        let deg = |t: f64| {
            format!(
                "{} °C",
                format!("{t:.1}").trim_end_matches(".0").replace('.', ",")
            )
        };
        let (ts, tr_) = (deg(set.supply_c), deg(set.supply_c - set.sigma_k));
        for (name, rgb, dashes, t) in [
            (
                "underfloor heating - supply",
                crate::heatplan::SUPPLY,
                None,
                &ts,
            ),
            (
                "underfloor heating - return",
                crate::heatplan::RETURN,
                Some(crate::heatplan::DASH),
                &tr_,
            ),
        ] {
            let a = DVec2::new(0.0, y - LINE / 2.0);
            crate::heatplan::strips(
                &mut items,
                view,
                &[a, a + DVec2::X * SAMPLE],
                rgb,
                dashes,
                1.0,
            );
            text(
                &mut items,
                DVec2::new(ind, y - LINE / 2.0),
                &format!("{} {pipe}, {t}", tr(name)),
                TEXT,
                None,
            );
            y -= LINE + 1.0;
        }
        // the radiators' pipes from the manifold, green, and the source's
        // to it, dark blue, as the office's legend (George 2026-11-29)
        let roles = crate::mep::heating_roles(model);
        let rgb = |c: u32| {
            [
                ((c >> 16) & 0xff) as f32 / 255.0,
                ((c >> 8) & 0xff) as f32 / 255.0,
                (c & 0xff) as f32 / 255.0,
            ]
        };
        for (c, names, temps) in [
            (
                crate::mep::RADIATOR_PIPE,
                [
                    "radiator heating circuit - supply",
                    "radiator heating circuit - return",
                ],
                [set.radiator_supply_c, set.radiator_return_c],
            ),
            (
                crate::mep::SOURCE_PIPE,
                [
                    "from the heat source to the manifold - supply",
                    "from the heat source to the manifold - return",
                ],
                [set.supply_c, set.supply_c - set.sigma_k],
            ),
        ] {
            let drawn = c == crate::mep::RADIATOR_PIPE
                && !creabim_services::floorheat::radiator_ways(
                    model,
                    &crate::heatplan::design_of(model),
                )
                .is_empty();
            if !drawn && !roles.values().any(|v| *v == c) {
                continue;
            }
            for (k, (name, t)) in names.iter().zip(temps).enumerate() {
                let a = DVec2::new(0.0, y - LINE / 2.0);
                crate::heatplan::strips(
                    &mut items,
                    view,
                    &[a, a + DVec2::X * SAMPLE],
                    rgb(c),
                    (k == 1).then_some((3.0, 1.5)),
                    1.0,
                );
                text(
                    &mut items,
                    DVec2::new(ind, y - LINE / 2.0),
                    &format!("{}, {}", tr(name), deg(t)),
                    TEXT,
                    None,
                );
                y -= LINE + 1.0;
            }
        }
        // the edge of a heated field
        let a = DVec2::new(0.0, y - LINE / 2.0);
        crate::heatplan::strips(
            &mut items,
            view,
            &[a, a + DVec2::X * SAMPLE],
            crate::heatplan::FIELD,
            Some((1.5, 1.0)),
            1.0,
        );
        text(
            &mut items,
            DVec2::new(ind, y - LINE / 2.0),
            &tr("edge of a heated field"),
            TEXT,
            None,
        );
        y -= LINE + 1.0;
        // the area of transit pipes: a yellow wash under the dashed edge
        let a = DVec2::new(0.0, y - LINE / 2.0);
        items.push(PlanItem::Shade {
            id: view,
            points: vec![
                a - DVec2::Y * 1.2,
                a + DVec2::new(SAMPLE, -1.2),
                a + DVec2::new(SAMPLE, 1.2),
                a + DVec2::Y * 1.2,
            ],
            rgb: crate::heatplan::TRANSIT,
        });
        crate::heatplan::strips(
            &mut items,
            view,
            &[
                a - DVec2::Y * 1.2,
                a + DVec2::new(SAMPLE, -1.2),
                a + DVec2::new(SAMPLE, 1.2),
                a + DVec2::Y * 1.2,
                a - DVec2::Y * 1.2,
            ],
            crate::heatplan::FIELD,
            Some((1.5, 1.0)),
            1.0,
        );
        text(
            &mut items,
            DVec2::new(ind, y - LINE / 2.0),
            &tr("area of transit pipes"),
            TEXT,
            None,
        );
        y -= LINE + 2.0;
        // a movement joint between loops
        let a = DVec2::new(0.0, y - LINE / 2.0);
        crate::heatplan::strips(
            &mut items,
            view,
            &[a, a + DVec2::X * SAMPLE],
            crate::heatplan::JOINT,
            Some(crate::heatplan::JOINT_DASH),
            1.0,
        );
        text(
            &mut items,
            DVec2::new(ind, y - LINE / 2.0),
            &tr("movement joint between loops"),
            TEXT,
            None,
        );
        y -= LINE + 1.0;
        // a pipe in its sleeve: the pipe, the sleeve's dashed rectangle
        // round it
        let a = DVec2::new(0.0, y - LINE / 2.0);
        crate::heatplan::strips(
            &mut items,
            view,
            &[a, a + DVec2::X * SAMPLE],
            crate::heatplan::SUPPLY,
            None,
            1.0,
        );
        let (l, r) = (a + DVec2::X * SAMPLE * 0.25, a + DVec2::X * SAMPLE * 0.75);
        let h = DVec2::Y * 0.8;
        crate::heatplan::strips(
            &mut items,
            view,
            &[l - h, r - h],
            crate::heatplan::SLEEVE,
            Some((0.8, 0.4)),
            1.0,
        );
        crate::heatplan::strips(
            &mut items,
            view,
            &[l + h, r + h],
            crate::heatplan::SLEEVE,
            Some((0.8, 0.4)),
            1.0,
        );
        crate::heatplan::strips(
            &mut items,
            view,
            &[l - h, l + h],
            crate::heatplan::SLEEVE,
            None,
            1.0,
        );
        crate::heatplan::strips(
            &mut items,
            view,
            &[r - h, r + h],
            crate::heatplan::SLEEVE,
            None,
            1.0,
        );
        text(
            &mut items,
            DVec2::new(ind, y - LINE / 2.0),
            &tr("pipes in a sleeve"),
            TEXT,
            None,
        );
        y -= LINE + 1.0;
        // what the pipes passing through heated rooms are insulated with
        // (George 2026-11-29: in the legend, not on the plan)
        let design = crate::heatplan::design_of(model);
        let tubes: Vec<String> = design
            .rooms
            .iter()
            .filter(|x| x.insulate)
            .filter_map(|x| x.transit_tube.as_ref().map(|t| t.name.clone()))
            .fold(vec![], |mut v, n| {
                if !v.contains(&n) {
                    v.push(n);
                }
                v
            });
        if !tubes.is_empty() {
            let line = format!(
                "{}: {}",
                tr("Pipes passing through insulated"),
                tubes.join(", ")
            );
            for l in wrap(&line, tw, TEXT) {
                text(&mut items, DVec2::new(ind, y - LINE / 2.0), &l, TEXT, None);
                y -= LINE;
            }
        }
        y -= 3.0;
    }
    let rows = if of(Trade::Plumbing) {
        creabim_services::fixturespec::legend(model, None)
    } else {
        vec![]
    };
    if !rows.is_empty() {
        text(
            &mut items,
            DVec2::new(0.0, y - HEAD / 2.0),
            &tr("SANITARY FIXTURES"),
            HEAD,
            None,
        );
        y -= HEAD + 3.0;
        for r in &rows {
            text(
                &mut items,
                DVec2::new(2.0, y - LINE / 2.0),
                &r.spec.mark,
                TEXT + 0.6,
                Some(crate::mep::LABEL_GREEN),
            );
            for line in creabim_services::fixturespec::legend_lines(&r.spec) {
                for l in wrap(&line, tw, TEXT) {
                    text(&mut items, DVec2::new(ind, y - LINE / 2.0), &l, TEXT, None);
                    y -= LINE;
                }
            }
            y -= 1.5;
        }
    }
    // the site plan's legend names no trade's equipment
    let equipment = if site || !vzt_list.is_empty() {
        vec![]
    } else {
        equipment(model, trade)
    };
    if !equipment.is_empty() {
        y -= 1.5;
        text(
            &mut items,
            DVec2::new(0.0, y - HEAD / 2.0),
            &tr("EQUIPMENT"),
            HEAD,
            None,
        );
        y -= HEAD + 3.0;
        let mut i = 0;
        while i < equipment.len() {
            let (lead, name) = &equipment[i];
            let lead_y = y;
            text(
                &mut items,
                DVec2::new(2.0, y - LINE / 2.0),
                lead,
                TEXT + 0.6,
                Some(crate::mep::LABEL_GREEN),
            );
            for l in wrap(name, tw, TEXT) {
                text(&mut items, DVec2::new(ind, y - LINE / 2.0), &l, TEXT, None);
                y -= LINE;
            }
            i += 1;
            // a code's parts explained under it (a radiator's or a
            // valve's): a line from each part down and across to its
            // words, the last part's on top so none cross (George
            // 2026-11-29, as the office's sample draws them)
            let rows: Vec<&str> = equipment[i..]
                .iter()
                .take_while(|(l, t)| l.is_empty() && t.starts_with("– "))
                .map(|(_, t)| t.trim_start_matches("– "))
                .collect();
            let parts = code_parts(lead);
            let skip = parts.len().wrapping_sub(rows.len());
            if rows.is_empty() || skip > 1 {
                y -= 1.5;
                continue;
            }
            // from under the code's letters, clear of them (George 2026-11-29)
            let top = lead_y - LINE / 2.0 - (TEXT + 0.6) / 2.0 - 0.6;
            let size = TEXT + 0.6;
            for (k, (a, b)) in parts[skip..].iter().rev().enumerate() {
                let x = 2.0
                    + crate::paper::text_width(&lead[..*a], size)
                    + crate::paper::text_width(&lead[*a..*b], size) / 2.0;
                let mid = y - 1.5 - LINE / 2.0;
                items.push(PlanItem::Line {
                    id: view,
                    pen: Pen::Projection,
                    a: DVec2::new(x, top),
                    b: DVec2::new(x, mid),
                });
                items.push(PlanItem::Line {
                    id: view,
                    pen: Pen::Projection,
                    a: DVec2::new(x, mid),
                    b: DVec2::new(ind - 1.0, mid),
                });
                let words = rows[rows.len() - 1 - k];
                // a row apart as the other rows of the legend
                y -= 1.5;
                for l in wrap(words, tw, TEXT) {
                    text(&mut items, DVec2::new(ind, y - LINE / 2.0), &l, TEXT, None);
                    y -= LINE;
                }
            }
            i += rows.len();
            y -= 1.5;
        }
    }
    // the devices on the ducts, by their position numbers in the plan
    let air = if of(Trade::Ventilation) && vzt_list.is_empty() {
        crate::mep::air_positions(model)
    } else {
        vec![]
    };
    if !air.is_empty() {
        y -= 1.5;
        text(
            &mut items,
            DVec2::new(0.0, y - HEAD / 2.0),
            &tr("VENTILATION DEVICES"),
            HEAD,
            None,
        );
        y -= HEAD + 3.0;
        let mut device = 0;
        for a in &air {
            // each device under its own line: "1 Rekuperácia"
            if a.device != device {
                device = a.device;
                let what = if a.device_name.is_empty() {
                    tr("Other devices")
                } else {
                    a.device_name.clone()
                };
                text(
                    &mut items,
                    DVec2::new(0.0, y - LINE / 2.0),
                    &format!("{} {what}", a.device),
                    TEXT + 0.6,
                    None,
                );
                y -= LINE + 1.0;
            }
            text(
                &mut items,
                DVec2::new(2.0, y - LINE / 2.0),
                &a.label(),
                TEXT + 0.6,
                Some(crate::mep::LABEL_GREEN),
            );
            let name = format!("{}, {} {}", a.name, a.valves.len(), tr("pcs"));
            for l in wrap(&name, tw, TEXT) {
                text(&mut items, DVec2::new(ind, y - LINE / 2.0), &l, TEXT, None);
                y -= LINE;
            }
            y -= 1.5;
        }
    }
    // the list beside the rest, a column of its own, so the legend fits
    // a sheet's height (George's A3 plan sheets)
    if !vzt_list.is_empty() {
        crate::vztlegend::draw_list(&mut items, view, &vzt_list, -2.0, ind + tw + 10.0, ind + tw);
    }
    let devices = if of(Trade::Electrical) {
        devices(model)
    } else {
        vec![]
    };
    if !devices.is_empty() {
        y -= 1.5;
        text(
            &mut items,
            DVec2::new(0.0, y - HEAD / 2.0),
            &tr("ELECTRICAL DEVICES"),
            HEAD,
            None,
        );
        y -= HEAD + 3.0;
        for row in &devices {
            let name = format!("{}, {} {}", row.name, row.count, tr("pcs"));
            let lines = wrap(&name, tw, TEXT);
            let words = lines.len() as f64 * LINE;
            let tall = words.max(symbol_height(row));
            device_symbol(
                &mut items,
                view,
                row,
                DVec2::new(SYMBOL_BOX.x / 2.0, y - tall / 2.0),
            );
            let mut ty = y - (tall - words) / 2.0;
            for l in lines {
                text(&mut items, DVec2::new(ind, ty - LINE / 2.0), &l, TEXT, None);
                ty -= LINE;
            }
            y -= tall + 1.5;
        }
    }
    let notes = notes(model, view);
    if !notes.is_empty() {
        y -= 1.5;
        text(
            &mut items,
            DVec2::new(0.0, y - HEAD / 2.0),
            &format!("{}:", tr("NOTE")),
            HEAD,
            None,
        );
        y -= HEAD + 3.0;
        for n in &notes {
            let n = format!("- {}", n.trim_start_matches("- "));
            // the site plan's notes keep their case (S-JTSK, Bpv)
            let n = if site && !zti { n } else { n.to_uppercase() };
            for l in wrap(&n, ind + tw, TEXT) {
                text(&mut items, DVec2::new(0.0, y - LINE / 2.0), &l, TEXT, None);
                y -= LINE;
            }
            y -= 1.0;
        }
        // the project's zero above the sea, as the office's legends close
        let zero = model.project_info().map_or(0.0, |p| p.1.elevation);
        if zero.abs() > 1e-9 {
            y -= 1.5;
            text(
                &mut items,
                DVec2::new(0.0, y - LINE / 2.0),
                &if site {
                    format!(
                        "±0,000 = {} {}",
                        format!("{zero:.3}").replace('.', ","),
                        tr("m above sea level Bpv")
                    )
                } else {
                    format!("±0,000 = {}", format!("{zero:.2}").replace('.', ","))
                },
                TEXT + 0.6,
                None,
            );
            y -= LINE + 0.6;
        }
        // a heating drawing's design outside temperature
        if heated {
            y -= 1.5;
            let te = creabim_services::floorheat::heat_opts(model).te;
            text(
                &mut items,
                DVec2::new(0.0, y - LINE / 2.0),
                &format!("te = {te:.0} °C"),
                TEXT + 0.6,
                None,
            );
        }
    }
    if !site
        && systems.is_empty()
        && rows.is_empty()
        && !heated
        && equipment.is_empty()
        && devices.is_empty()
        && air.is_empty()
        && marked.is_empty()
        && vzt_list.is_empty()
        && !vzt_symbols
        && !vzt_words
    {
        text(
            &mut items,
            DVec2::new(0.0, y - LINE / 2.0),
            &tr("No pipes or sanitary fixtures in the model yet."),
            TEXT,
            None,
        );
    }
    PlanView { items }
}

/// The site plan the site legend `legend` explains: one on the same
/// sheet, else one placed on a sheet, else the first.
pub fn site_plan_of(model: &Model, legend: ElementId) -> Option<ElementId> {
    // a trade's site plan has a legend of its own (George 2026-12-30)
    let trade = trade_of(model, legend);
    let sites: Vec<ElementId> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::View(v)
                if v.callout.is_none()
                    && matches!(v.kind, creabim_core::ViewKind::Plan { .. })
                    && v.graphics.range.is_site()
                    && v.trade == trade =>
            {
                Some(e.id)
            }
            _ => None,
        })
        .collect();
    let sheet_of = |view: ElementId| {
        model.iter().find_map(|e| match &e.kind {
            ElementKind::Viewport(vp) if vp.view == view => Some(vp.sheet),
            _ => None,
        })
    };
    let own = sheet_of(legend);
    sites
        .iter()
        .find(|s| own.is_some() && sheet_of(**s) == own)
        .or_else(|| sites.iter().find(|s| sheet_of(**s).is_some()))
        .or(sites.first())
        .copied()
}

/// The site plan's legend made where it is missing and put on the site
/// plan's sheet where it is on none (George 2026-11-29: his site plan,
/// drawn before its networks, never got one): the changes (perhaps
/// none) and the legend; none when the project has no site plan.
pub fn ensure_site_legend(model: &Model) -> Option<(creabim_core::Transaction, ElementId)> {
    use creabim_core::{Element, Transaction};
    let mut m = model.clone();
    let mut tx = Transaction::new("Site plan legend");
    let mut legend = model.iter().find_map(|e| match &e.kind {
        ElementKind::View(v) if v.site_legend && v.trade.is_none() => Some(e.id),
        _ => None,
    });
    let site = site_plan_of(model, legend.unwrap_or_default())?;
    if legend.is_none() {
        let mut v = creabim_core::View::schedule(creabim_core::ScheduleCategory::ServicesLegend);
        v.site_legend = true;
        let e = Element::new(tr("Site plan legend"), ElementKind::View(v));
        legend = Some(e.id);
        Transaction::new("one")
            .insert(e.clone())
            .apply(&mut m)
            .ok()?;
        tx = tx.insert(e);
    }
    let legend = legend?;
    let placed = m
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Viewport(vp) if vp.view == legend));
    let sheet = m.iter().find_map(|e| match &e.kind {
        ElementKind::Viewport(vp) if vp.view == site => Some(vp.sheet),
        _ => None,
    });
    if let (false, Some(sheet)) = (placed, sheet) {
        let at = crate::sheet::legend_spot(&m, sheet, legend);
        let vp = crate::sheet::new_viewport(&m, sheet, legend, at);
        tx = tx.insert(Element::new("Viewport", ElementKind::Viewport(vp)));
    }
    Some((tx, legend))
}

/// A sample row: what `draw` puts in the sample's column at its middle
/// height, and the words beside it; the next row's top.
#[allow(clippy::too_many_arguments)]
fn row(
    items: &mut Vec<PlanItem>,
    view: ElementId,
    y: f64,
    ind: f64,
    tw: f64,
    words: &str,
    tall: f64,
    draw: impl FnOnce(&mut Vec<PlanItem>, DVec2),
) -> f64 {
    let lines = wrap(words, tw, TEXT);
    let h = (lines.len() as f64 * LINE).max(tall);
    draw(items, DVec2::new(0.0, y - h / 2.0));
    let mut ty = y - (h - lines.len() as f64 * LINE) / 2.0;
    for l in lines {
        items.push(PlanItem::Text {
            id: view,
            at: DVec2::new(ind, ty - LINE / 2.0),
            text: l,
            size: TEXT,
            align: Anchor::Start,
            mm: 1.0,
            rgb: None,
            bold: false,
        });
        ty -= LINE;
    }
    y - h - 1.5
}

/// Is `t` a parcel's number as the cadastral map writes it (1992,
/// 1992/2)?
fn parcel_number(t: &str) -> bool {
    let t = t.trim();
    let mut parts = t.split('/');
    let digits =
        |p: Option<&str>| p.is_some_and(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    digits(parts.next()) && parts.clone().count() <= 1 && parts.all(|p| digits(Some(p)))
}

/// A paved area's legend text, in the application's language: the name
/// the designer gave it, with its surface material in brackets, e.g.
/// "Spevnená plocha parkovania (dlažba, betónové platne)" (George
/// 2026-12-10: the legend showed the library's English key "Paving,
/// concrete flags" and not his area). An area still named by default
/// reads "spevnené plochy (…)".
fn area_legend_name(
    model: &Model,
    e: &creabim_core::Element,
    s: &creabim_core::site::Site,
) -> String {
    // "Dlažba" → "dlažba" inside the bracket, "PREMAC" stays
    let soft = |t: String| {
        let mut c = t.chars();
        match (c.next(), c.next()) {
            (Some(a), Some(b)) if a.is_uppercase() && b.is_lowercase() => {
                a.to_lowercase().chain(t.chars().skip(1)).collect()
            }
            _ => t,
        }
    };
    let own = e.name.trim();
    let default = own.is_empty() || own == s.label();
    let name = if default {
        soft(tr(s.label()))
    } else {
        tr(own)
    };
    let material = s
        .material
        .and_then(|m| model.get(m))
        .map(|m| tr(m.name.trim()))
        .filter(|m| !m.is_empty());
    match material {
        Some(m) if m != name => format!("{name} ({})", soft(m)),
        _ => name,
    }
}

/// The site legend's rows for what its site plan draws of its own: the
/// building as the site plan fills it, the roof's outline, the map's
/// layers in their styles (with a parcel's number as the map writes
/// them), the paving and planting, the spot heights and S-JTSK
/// coordinates as placed; each only when the site plan has it. The next
/// row's top.
fn site_rows(
    model: &Model,
    view: ElementId,
    items: &mut Vec<PlanItem>,
    mut y: f64,
    ind: f64,
    tw: f64,
) -> f64 {
    use creabim_core::site::SiteForm;
    let Some(site) = site_plan_of(model, view) else {
        return y;
    };
    let Some(ElementKind::View(sv)) = model.get(site).map(|e| &e.kind) else {
        return y;
    };
    let start = items.len();
    let head_at = y;
    y -= HEAD + 3.0;
    // the building: its outer walls filled dark grey, outlined heavy
    // (a structure without walls: its columns)
    let has = |f: fn(&ElementKind) -> bool| {
        sv.graphics.range.footprint && model.iter().any(|e| f(&e.kind))
    };
    let walls = has(|k| matches!(k, ElementKind::Wall(_)));
    let building = walls || has(|k| matches!(k, ElementKind::Column(_)));
    if building {
        y = row(
            items,
            view,
            y,
            ind,
            tw,
            &if walls {
                tr("proposed building (outer walls with thermal insulation)")
            } else {
                tr("proposed structure (columns)")
            },
            4.0,
            |items, a| {
                let pts = vec![
                    a + DVec2::new(0.0, -1.5),
                    a + DVec2::new(SAMPLE, -1.5),
                    a + DVec2::new(SAMPLE, 1.5),
                    a + DVec2::new(0.0, 1.5),
                ];
                items.push(PlanItem::Shade {
                    id: view,
                    points: pts.clone(),
                    rgb: crate::sitefoot::GREY,
                });
                items.push(PlanItem::Polygon {
                    id: view,
                    pen: Pen::Cut,
                    points: pts,
                });
            },
        );
    }
    // the roof's outline as the site plan draws it
    if has(|k| matches!(k, ElementKind::Roof(_))) {
        y = row(
            items,
            view,
            y,
            ind,
            tw,
            &tr("outline of the roof"),
            3.0,
            |items, a| {
                items.push(PlanItem::Line {
                    id: view,
                    pen: Pen::Drafted(creabim_core::LineLook {
                        pen: creabim_core::LinePen::VeryThin,
                        kind: creabim_core::LineType::DashDotDot,
                    }),
                    a,
                    b: a + DVec2::X * SAMPLE,
                });
            },
        );
    }
    // the buildings that stand there already, on the plot and next door,
    // each look once (George 2026-12-30)
    if sv.graphics.range.is_site() {
        let k = 1000.0 / sv.scale.max(1.0);
        let mut looks: Vec<creabim_core::site::Existing> = vec![];
        for b in crate::existing::all(model) {
            if !looks.contains(&b.existing) {
                looks.push(b.existing);
            }
        }
        looks.sort_by_key(|x| x.neighbour);
        for x in looks {
            let words = tr(if x.neighbour {
                "existing building on a neighbouring plot"
            } else {
                "existing building on the plot"
            });
            y = row(items, view, y, ind, tw, &words, 5.0, |items, a| {
                let pts = vec![
                    a + DVec2::new(0.0, -2.5),
                    a + DVec2::new(SAMPLE, -2.5),
                    a + DVec2::new(SAMPLE, 2.5),
                    a + DVec2::new(0.0, 2.5),
                ];
                let pattern = x.pattern.scaled(k);
                for (p, q) in crate::parts::pattern_lines(&pattern, std::slice::from_ref(&pts)) {
                    items.push(PlanItem::Line {
                        id: view,
                        pen: Pen::Fine,
                        a: p,
                        b: q,
                    });
                }
                for i in 0..4 {
                    items.push(PlanItem::Line {
                        id: view,
                        pen: Pen::Drafted(x.look),
                        a: pts[i],
                        b: pts[(i + 1) % 4],
                    });
                }
            });
        }
    }
    // the map's layers, as its sheet prints them: in their styles, faded
    // as the map is
    let mut seen: Vec<String> = vec![];
    let mut parcel: Option<(String, [f32; 3])> = None;
    let mut surveys: Vec<(String, [f32; 3], bool)> = vec![];
    let texts = crate::refs::items(model, site, false)
        .into_iter()
        .chain(crate::refs::items(model, site, true));
    let texts: Vec<PlanItem> = texts.collect();
    for (rid, r) in creabim_core::reference::in_view(model, site) {
        if r.hidden || r.opacity <= 0.0 {
            continue;
        }
        let a = r.opacity.clamp(0.0, 1.0);
        let fade = |c: [u8; 3]| c.map(|v| 1.0 - (1.0 - v as f32 / 255.0) * a);
        for st in &r.layer_styles {
            let words = creabim_core::reference::map_layer_meaning(&st.layer)
                .map(tr)
                .unwrap_or_else(|| st.layer.clone());
            if seen.contains(&words) {
                continue;
            }
            seen.push(words.clone());
            let (rgb, dashed) = (fade(st.rgb), st.dashed);
            y = row(items, view, y, ind, tw, &words, 3.0, |items, a| {
                items.push(PlanItem::Curve {
                    id: view,
                    points: vec![a, a + DVec2::X * SAMPLE],
                    rgb,
                    dashed,
                    width: 0.0,
                });
            });
        }
        // another drawing put in the plan, a surveyor's: its line in the
        // colour it is drawn in, under the name given to it (George
        // 2026-12-30)
        if r.layer_styles.is_empty() && !r.no_legend {
            let drawn = texts.iter().find_map(|i| match i {
                PlanItem::Curve {
                    id, rgb, dashed, ..
                } if *id == rid => Some((*rgb, *dashed)),
                _ => None,
            });
            if let Some((rgb, dashed)) = drawn {
                let name = model.get(rid).map(|e| e.name.as_str()).unwrap_or("");
                let words = creabim_core::reference::given_name(name)
                    .map_or_else(|| tr("Geodetic survey"), str::to_string);
                if !seen.contains(&words) {
                    seen.push(words.clone());
                    surveys.push((words, rgb, dashed));
                }
            }
        }
        if parcel.is_none() && !r.layer_styles.is_empty() {
            parcel = texts.iter().find_map(|i| match i {
                PlanItem::Text { id, text, rgb, .. } if *id == rid && parcel_number(text) => {
                    Some((text.trim().to_string(), rgb.unwrap_or([0.0; 3])))
                }
                _ => None,
            });
        }
    }
    if let Some((number, rgb)) = parcel {
        y = row(
            items,
            view,
            y,
            ind,
            tw,
            &tr("parcel number (cadastral map)"),
            3.0,
            |items, a| {
                items.push(PlanItem::Text {
                    id: view,
                    at: a + DVec2::X * SAMPLE / 2.0,
                    text: number,
                    size: TEXT,
                    align: Anchor::Middle,
                    mm: 1.0,
                    rgb: Some(rgb),
                    bold: false,
                });
            },
        );
    }
    for (words, rgb, dashed) in surveys {
        y = row(items, view, y, ind, tw, &words, 3.0, |items, a| {
            items.push(PlanItem::Curve {
                id: view,
                points: vec![a, a + DVec2::X * SAMPLE],
                rgb,
                dashed,
                width: 0.0,
            });
        });
    }
    // paving and planting, each kind once, at the site plan's scale
    let k = 1000.0 / sv.scale.max(1.0);
    let mut areas: Vec<(String, creabim_core::site::Pattern)> = vec![];
    let mut plants: Vec<creabim_core::site::PlantForm> = vec![];
    for e in model.iter() {
        let ElementKind::Site(s) = &e.kind else {
            continue;
        };
        match &s.form {
            SiteForm::Area { pattern, .. } => {
                let name = area_legend_name(model, e, s);
                if !areas.iter().any(|(n, p)| *n == name && p == pattern) {
                    areas.push((name, *pattern));
                }
            }
            SiteForm::Plant { form, .. } if !plants.contains(form) => plants.push(*form),
            _ => {}
        }
    }
    for (name, pattern) in &areas {
        let scaled = pattern.scaled(k);
        y = row(items, view, y, ind, tw, name, 5.0, |items, a| {
            let pts = vec![
                a + DVec2::new(0.0, -2.5),
                a + DVec2::new(SAMPLE, -2.5),
                a + DVec2::new(SAMPLE, 2.5),
                a + DVec2::new(0.0, 2.5),
            ];
            for (p, q) in crate::parts::pattern_lines(&scaled, std::slice::from_ref(&pts)) {
                items.push(PlanItem::Line {
                    id: view,
                    pen: Pen::Fine,
                    a: p,
                    b: q,
                });
            }
            items.push(PlanItem::Polygon {
                id: view,
                pen: Pen::Projection,
                points: pts,
            });
        });
    }
    for form in &plants {
        y = row(
            items,
            view,
            y,
            ind,
            tw,
            &tr(form.label()).to_lowercase(),
            7.0,
            |items, a| {
                crate::parts::plant_symbol(items, view, a + DVec2::X * SAMPLE / 2.0, *form, 3.0);
            },
        );
    }
    // the spot heights and coordinate marks placed in the site plan, each
    // kind once, drawn as there with what it reads there
    let mut kinds: Vec<&'static str> = vec![];
    for e in model.iter() {
        let ElementKind::Dimension(d) = &e.kind else {
            continue;
        };
        if d.view != site || d.kind != creabim_core::DimensionKind::Spot {
            continue;
        }
        let Some(PlanItem::Annotation { item, .. }) = crate::annotate::spot(model, sv, e.id, d)
        else {
            continue;
        };
        let crate::annotation::Shape::Spot {
            at, text_at, cross, ..
        } = item.shape
        else {
            continue;
        };
        let pattern = d
            .pattern
            .as_deref()
            .unwrap_or(creabim_core::annotation::SPOT_PATTERN);
        let words = if cross {
            "point coordinates in S-JTSK (Y, X)"
        } else if pattern.contains("{Bpv}") {
            "spot height in metres above sea level (Bpv)"
        } else {
            "spot height from ±0,000 (m)"
        };
        if kinds.contains(&words) {
            continue;
        }
        kinds.push(words);
        let lines = item.text.lines().count().max(1) as f64;
        let tall = lines * item.look.size * 1.6 + 2.0;
        let dir = (text_at - at)
            .try_normalize()
            .unwrap_or(DVec2::new(1.0, 1.0).normalize());
        let mut item = item.clone();
        // its words past the mark's text, which runs wider than the column
        let wide = item
            .text
            .lines()
            .map(|l| crate::paper::text_width(l, item.look.size))
            .fold(0.0, f64::max)
            + 4.5;
        let at = ind.max(wide + 3.0);
        y = row(
            items,
            view,
            y,
            at,
            (tw - (at - ind)).max(20.0),
            &tr(words),
            tall,
            |items, a| {
                let p = a + DVec2::new(2.0, -tall / 2.0 + 1.5);
                let q =
                    p + DVec2::new(dir.x.abs().max(0.5), dir.y.abs().max(0.5)).normalize() * 3.0;
                item.shape = crate::annotation::Shape::Spot {
                    at: p,
                    text_at: q,
                    plan: true,
                    cross,
                    short: false,
                };
                item.mm = 1.0;
                items.push(PlanItem::Annotation { id: view, item });
            },
        );
    }
    if items.len() == start {
        return head_at;
    }
    items.insert(
        start,
        PlanItem::Text {
            id: view,
            at: DVec2::new(0.0, head_at - HEAD / 2.0),
            text: tr("SITE AND MAP"),
            size: HEAD,
            align: Anchor::Start,
            mm: 1.0,
            rgb: None,
            bold: false,
        },
    );
    y - 3.0
}

/// The site plan's usual notes: the coordinates' and heights' systems
/// when the project lies in S-JTSK.
fn site_notes(model: &Model) -> Vec<String> {
    let jtsk = model.project_info().is_some_and(|(_, i)| i.sjtsk.is_some());
    if jtsk {
        vec![tr("Coordinate system S-JTSK, height system Bpv.")]
    } else {
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_codes_parts_are_its_digits_sizes_and_settings() {
        let p = |c: &str| -> Vec<String> {
            code_parts(c)
                .iter()
                .map(|(a, b)| c[*a..*b].to_string())
                .collect()
        };
        assert_eq!(p("21VK/50 100"), ["2", "1", "VK", "50", "100"]);
        assert_eq!(p("KLCM/70/75"), ["KLCM", "70", "75"]);
        assert_eq!(p("TS-90-V/10/1,0"), ["TS-90-V", "10", "1,0"]);
    }
    use creabim_core::mep::Pipe;
    use creabim_core::{Document, Element, Transaction};
    use glam::DVec3;

    /// Under the fixtures the legend writes its notes: the usual ones
    /// of the pipes drawn, or the view's own, a line each.
    #[test]
    fn the_legend_closes_with_notes_its_own_or_the_usual() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let legend = Element::new(
            "Legend",
            ElementKind::View(creabim_core::View::schedule(
                creabim_core::ScheduleCategory::ServicesLegend,
            )),
        );
        let id = legend.id;
        let pipe = Element::new(
            "Pipe",
            ElementKind::Pipe(Pipe {
                level,
                system: "SV".into(),
                start: DVec3::ZERO,
                end: DVec3::X,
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
        );
        assert!(notes(doc.model(), id).is_empty());
        doc.commit(Transaction::new("t").insert(legend.clone()).insert(pipe))
            .unwrap();
        // water pipes: insulation, sleeves, the public mains
        assert_eq!(notes(doc.model(), id).len(), 3);
        let texts = |m: &Model| {
            drawing(id, "Legend", m)
                .items
                .iter()
                .filter_map(|i| match i {
                    PlanItem::Text { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(texts(doc.model()).iter().any(|t| t == "NOTE:"));
        let mut own = legend.clone();
        if let ElementKind::View(v) = &mut own.kind {
            v.notes = "First\n\n- Second".into();
        }
        doc.commit(Transaction::new("t").replace(legend, own))
            .unwrap();
        assert_eq!(notes(doc.model(), id), ["First", "- Second"]);
        let t = texts(doc.model());
        assert!(t.iter().any(|t| t == "- FIRST") && t.iter().any(|t| t == "- SECOND"));
    }

    #[test]
    fn the_legend_lists_the_systems_in_use_with_their_lines() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let view = ElementId::new();
        assert!(systems(doc.model()).is_empty());
        let mut tx = Transaction::new("pipes");
        for system in ["TV", "SV", "SV"] {
            tx = tx.insert(Element::new(
                "Pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: system.into(),
                    start: DVec3::ZERO,
                    end: DVec3::X,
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
        let ss = systems(doc.model());
        // in the systems' order, each once, with its pipe type's name
        assert_eq!(
            ss.iter().map(|(s, _)| s.code).collect::<Vec<_>>(),
            vec!["SV", "TV"]
        );
        assert_eq!(ss[0].1.len(), 1);
        let d = drawing(view, "Legend", doc.model());
        let texts: Vec<&str> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(texts[..2], ["Legend", "PIPES"]);
        assert!(texts[2].starts_with("Cold water - "));
        // cold water's sample: dashes and dots in its blue
        let strips = d
            .items
            .iter()
            .filter(|i| matches!(i, PlanItem::Shade { rgb, .. } if rgb[2] > 0.8))
            .count();
        assert!(strips >= 4, "{strips}");
    }

    #[test]
    fn the_electrical_legend_draws_each_device_with_its_symbol() {
        let m = creabim_core::starter::starter_house();
        let rows = devices(&m);
        assert!(rows.len() > 3);
        // each type once, counted, with the strokes the plans draw
        assert!(rows.iter().all(|r| r.count > 0 && !r.symbol.is_empty()));
        let socket = rows.iter().find(|r| r.name.contains("Double socket"));
        assert!(socket.is_some_and(|r| r.count > 1));
        // a small symbol keeps the plans' scale, a large one shrinks to
        // its row
        for r in &rows {
            let (lo, hi, k) = symbol_fit(r).unwrap();
            assert!(k <= SYMBOL_SCALE + 1e-9);
            assert!((hi.x - lo.x) * k <= SYMBOL_BOX.x + 1e-9);
            assert!(symbol_height(r) <= SYMBOL_BOX.y + 1e-9);
        }
    }

    #[test]
    fn the_site_networks_have_their_lines_in_the_legend() {
        use creabim_core::utility::{NetKind, NetState, UtilityLine};
        use creabim_core::{Element, Sketch, Transaction, Workplane};
        let mut m = Model::new();
        let mut tx = Transaction::new("nets");
        for (kind, state) in [
            (NetKind::FoulSewer, NetState::Proposed),
            (NetKind::Water, NetState::Existing),
            (NetKind::FoulSewer, NetState::Proposed),
        ] {
            let mut sk = Sketch::polyline(
                None,
                Workplane::ground(0.0),
                vec![DVec2::ZERO, DVec2::new(5.0, 0.0)],
                false,
            );
            sk.net = Some(UtilityLine {
                kind,
                state,
                note: String::new(),
                depth: None,
            });
            tx = tx.insert(Element::new("n", ElementKind::Sketch(sk)));
        }
        tx.apply(&mut m).unwrap();
        let nets = networks(&m);
        assert_eq!(nets.len(), 2);
        assert_eq!(nets[0].kind, NetKind::Water);
        let d = drawing(ElementId::default(), "Legend", &m);
        let texts: Vec<String> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        // a storey's ZTI legend: the site plan's networks are not drawn
        // there, so not listed either (George 2026-12-01)
        assert!(!texts.iter().any(|t| t == "UTILITY NETWORKS"), "{texts:?}");
        let mut zti = creabim_core::View::schedule(creabim_core::ScheduleCategory::ServicesLegend);
        zti.trade = Some(Trade::Plumbing);
        let ze = Element::new("Legenda ZTI", ElementKind::View(zti));
        let zid = ze.id;
        Transaction::new("z").insert(ze).apply(&mut m).unwrap();
        let d = drawing(zid, "Legend", &m);
        assert!(!d.items.iter().any(|i| matches!(i,
            PlanItem::Text { text, .. } if text == "UTILITY NETWORKS" || text == "SITE SYMBOLS")));
        // the site plan's legend: the networks alone
        let mut v = creabim_core::View::schedule(creabim_core::ScheduleCategory::ServicesLegend);
        v.site_legend = true;
        let ve = Element::new("Site legend", ElementKind::View(v));
        let vid = ve.id;
        Transaction::new("v").insert(ve).apply(&mut m).unwrap();
        let d = drawing(vid, "Legend", &m);
        let heads: Vec<String> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(heads.iter().any(|t| t == "UTILITY NETWORKS"));
        assert!(!heads.iter().any(|t| t == "PIPES"));
        // the rows without the map table's number, and one in the
        // designer's own words (George 2026-12-10)
        assert!(!heads.iter().any(|t| t.starts_with("6.")), "{heads:?}");
        let nets = networks(&m);
        let before = m.get(vid).unwrap().clone();
        let mut after = before.clone();
        if let ElementKind::View(v) = &mut after.kind {
            v.row_texts
                .insert(nets[0].key(), "SO 02 Vodovodná prípojka".into());
        }
        Transaction::new("t")
            .replace(before, after)
            .apply(&mut m)
            .unwrap();
        let d = drawing(vid, "Legend", &m);
        assert!(d.items.iter().any(|i| matches!(i,
            PlanItem::Text { text, .. } if text == "SO 02 Vodovodná prípojka")));
        // a pumping shaft on the site: its circle in the sewer's colour,
        // its mark and its line
        let le = Element::new(
            "L",
            ElementKind::Level(creabim_core::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let level = le.id;
        Transaction::new("l").insert(le).apply(&mut m).unwrap();
        let ps = creabim_core::catalogue::starter("starter/site-pumping-shaft-laura-l").unwrap();
        for at in [DVec2::new(10.0, 0.0), DVec2::new(14.0, 0.0)] {
            let (tx, _) = creabim_core::objects::place(&m, &ps, level, at, 0.0);
            tx.apply(&mut m).unwrap();
        }
        assert_eq!(site_objects(&m).len(), 1, "each type once");
        let d = drawing(vid, "Legend", &m);
        let texts: Vec<String> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|t| t == "PS PRŠ"), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("NORIA LUCA")), "{texts:?}");
        // drawn in the foul sewer's colour, heavy as proposed
        let sewer = creabim_core::utility::NetKind::FoulSewer.rgb();
        assert!(d
            .items
            .iter()
            .any(|i| matches!(i, PlanItem::Shade { rgb, .. } if *rgb == sewer)));
    }

    #[test]
    fn the_site_legend_lists_the_pipes_in_the_ground_not_the_houses() {
        use creabim_core::utility::{NetKind, NetState};
        let mut m = Model::new();
        let le = Element::new(
            "L",
            ElementKind::Level(creabim_core::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let level = le.id;
        let mut tx = Transaction::new("p").insert(le);
        for (system, ty) in [("TV", "HERZ"), ("SV", "PE100V")] {
            tx = tx.insert(Element::new(
                "Pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: system.into(),
                    start: DVec3::ZERO,
                    end: DVec3::new(20.0, 0.0, 0.0),
                    pipe_type: ty.into(),
                    nominal_mm: 25.0,
                    outer_mm: 25.0,
                    inner_mm: 20.4,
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
        let mut v = creabim_core::View::schedule(creabim_core::ScheduleCategory::ServicesLegend);
        v.site_legend = true;
        let ve = Element::new("Site legend", ElementKind::View(v));
        let vid = ve.id;
        tx.insert(ve).apply(&mut m).unwrap();
        let nets = networks(&m);
        assert_eq!(nets.len(), 1, "{nets:?}");
        assert_eq!(
            (nets[0].kind, nets[0].state),
            (NetKind::Water, NetState::Proposed)
        );
        let d = drawing(vid, "Legend", &m);
        let texts: Vec<String> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(!texts.iter().any(|t| t == "PIPES"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "UTILITY NETWORKS"), "{texts:?}");
    }

    #[test]
    fn a_paved_area_reads_by_its_own_name_and_material() {
        // George 2026-12-10: "Spevnená plocha parkovania" read as the
        // library key "Paving, concrete flags" in the site legend
        let mut m = Model::new();
        let le = Element::new(
            "L",
            ElementKind::Level(creabim_core::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let level = le.id;
        let (mat, new) =
            creabim_core::library::find_or_new(&m, "Paving, concrete flags").expect("library");
        let mut tx = Transaction::new("p").insert(le);
        if let Some(e) = new {
            tx = tx.insert(e);
        }
        tx.apply(&mut m).unwrap();
        let mut s = creabim_core::site::Site::area(
            level,
            vec![DVec2::ZERO, DVec2::X, DVec2::ONE],
            0.08,
            creabim_core::site::Pattern::None,
        );
        s.material = Some(mat);
        let named = Element::new("Spevnená plocha parkovania", ElementKind::Site(s.clone()));
        assert_eq!(
            area_legend_name(&m, &named, &s),
            "Spevnená plocha parkovania (paving, concrete flags)"
        );
        let plain = Element::new(s.label(), ElementKind::Site(s.clone()));
        assert_eq!(
            area_legend_name(&m, &plain, &s),
            "hard landscape (paving, concrete flags)"
        );
        s.material = None;
        assert_eq!(
            area_legend_name(&m, &named, &s),
            "Spevnená plocha parkovania"
        );
    }

    #[test]
    fn a_site_plan_drawn_without_a_legend_gets_one_on_its_sheet_once() {
        // George 2026-11-29: his site plan's sheet came before its networks
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut v = creabim_core::View::plan(level);
        v.graphics.range.from_above = true;
        v.graphics.range.footprint = true;
        v.scale = 200.0;
        let site = Element::new("Situácia", ElementKind::View(v));
        let sheet = Element::new(
            "Situácia",
            ElementKind::Sheet(creabim_core::Sheet::a("C00_SIT_001", "A3")),
        );
        let vp =
            crate::sheet::new_viewport(doc.model(), sheet.id, site.id, DVec2::new(150.0, 150.0));
        let (site_id, sheet_id) = (site.id, sheet.id);
        doc.commit(
            Transaction::new("site")
                .insert(site)
                .insert(sheet)
                .insert(Element::new("Viewport", ElementKind::Viewport(vp))),
        )
        .unwrap();
        let (tx, legend) = ensure_site_legend(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        let m = doc.model();
        assert!(m.iter().any(|e| matches!(&e.kind,
            ElementKind::Viewport(vp) if vp.view == legend && vp.sheet == sheet_id)));
        assert_eq!(site_plan_of(m, legend), Some(site_id));
        // a second time: nothing to do
        let (tx, again) = ensure_site_legend(m).unwrap();
        assert!(tx.ops.is_empty());
        assert_eq!(again, legend);
        // its rows: the building filled as the site plan fills it, the
        // site plan's own notes, no trade's equipment
        let d = drawing(legend, "Legend", m);
        let texts: Vec<String> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|t| t == "SITE AND MAP"), "{texts:?}");
        assert!(
            texts.iter().any(|t| t.starts_with("proposed building")),
            "{texts:?}"
        );
        assert!(!texts.iter().any(|t| t == "EQUIPMENT"), "{texts:?}");
        assert!(d.items.iter().any(|i| matches!(i,
            PlanItem::Shade { rgb, .. } if *rgb == crate::sitefoot::GREY)));
    }

    #[test]
    fn parcel_numbers_are_told_from_other_map_texts() {
        assert!(parcel_number("1992"));
        assert!(parcel_number("1992/2"));
        assert!(!parcel_number("č.d. 142"));
        assert!(!parcel_number("1992/"));
        assert!(!parcel_number("1/2/3"));
        assert!(!parcel_number("185,75"));
    }

    #[test]
    fn the_vzt_legend_numbers_the_devices_and_marks_the_insulation() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let duct = Element::new(
            "Duct",
            ElementKind::Pipe(Pipe {
                level,
                system: "VZO".into(),
                start: DVec3::new(0.0, 0.0, 2.5),
                end: DVec3::new(2.0, 0.0, 2.5),
                pipe_type: "VZK".into(),
                nominal_mm: 100.0,
                outer_mm: 100.0,
                inner_mm: 100.0,
                height_mm: None,
                insulation_mm: 30.0,
                insulation_set: true,
                mark: None,
                marks: Vec::new(),
                turn45: None,
                fits: vec![],
            }),
        );
        let mut fan = creabim_core::mep::Valve::new(duct.id, 0.5, "ventilator");
        fan.product = Some("SP-TD160-100-SILENT".into());
        let fan = Element::new("Fan", ElementKind::Valve(fan));
        let mut legend = Element::new(
            "Legenda VZT",
            ElementKind::View(creabim_core::View::schedule(
                creabim_core::ScheduleCategory::ServicesLegend,
            )),
        );
        if let ElementKind::View(v) = &mut legend.kind {
            v.trade = Some(Trade::Ventilation);
        }
        let id = legend.id;
        doc.commit(
            Transaction::new("t")
                .insert(duct)
                .insert(fan)
                .insert(legend),
        )
        .unwrap();
        let pos = crate::mep::air_positions(doc.model());
        assert_eq!(pos.len(), 1);
        assert_eq!(pos[0].number, 1);
        assert_eq!(pos[0].label(), "1.1");
        assert!(pos[0].name.contains("TD-160/100"));
        let texts: Vec<String> = drawing(id, "Legend", doc.model())
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        // a simple ventilation (no central unit): the symbols by product,
        // what the labels mean, the list of machines in the legend and
        // the office's closing notes (George 2026-12-14)
        assert!(texts.iter().any(|t| t == "SYMBOLS"));
        assert!(texts
            .iter()
            .any(|t| t.starts_with("Soler & Palau TD-160/100 N SILENT")));
        assert!(texts.iter().any(|t| t.starts_with("OS 2500 NP - ")));
        assert!(texts.iter().any(|t| t == "LIST OF MACHINES AND EQUIPMENT"));
        assert!(texts.iter().any(|t| t == "1.1"));
        assert!(!texts.iter().any(|t| t == "VENTILATION DEVICES"));
        assert!(texts.iter().any(|t| t.contains("INSEPARABLE PART")));
        assert!(texts.iter().any(|t| t.contains("insulation")));
        // the list kept apart: the positions only, as before
        let mut m = doc.model().clone();
        let old = m.get(id).unwrap().clone();
        let mut now = old.clone();
        if let ElementKind::View(v) = &mut now.kind {
            v.equipment_list = Some(false);
        }
        Transaction::new("t")
            .replace(old, now)
            .apply(&mut m)
            .unwrap();
        let texts: Vec<String> = drawing(id, "Legend", &m)
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|t| t == "VENTILATION DEVICES"));
        assert!(!texts.iter().any(|t| t == "LIST OF MACHINES AND EQUIPMENT"));
    }
}
