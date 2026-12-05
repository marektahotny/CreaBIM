//! The list of loads of the statics (výkaz zaťažení, George 2026-12-03):
//! what each wall, beam, lintel and footing carries, by load case, as
//! the take-down ([`creabim_services::statics`]) finds it with the
//! settings last written from the statics window.

use crate::schedule::{Column, Row, Schedule};
use creabim_core::fireparams;
use creabim_core::Model;
use creabim_services::statics::{self, Settings};

fn col(title: &'static str, width: f64, numeric: bool) -> Column {
    Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    }
}

fn comma(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

/// The settings the statics was last written with, else the defaults.
pub fn settings(model: &Model) -> Settings {
    creabim_core::results::settings_of(model, "statics").unwrap_or_default()
}

/// The project's norm tables with the application's under them.
pub fn tables(model: &Model) -> Vec<fireparams::ParamTable> {
    model
        .project_info()
        .map(|(_, p)| fireparams::effective(&p.fire_params))
        .unwrap_or_else(|| fireparams::app_tables().to_vec())
}

/// The list of loads.
pub fn load_schedule(model: &Model) -> Schedule {
    use creabim_core::words::tr;
    let s = settings(model);
    let t = tables(model);
    let td = statics::take_down(model, &s, &t);
    let cat = s.default_use.split('_').next().unwrap_or("A").to_string();
    let snow = if td.altitude > 1000.0 {
        "snow_above_1000"
    } else {
        "snow_up_to_1000"
    };
    let columns = vec![
        col("Kind", 22.0, false),
        col("Element", 30.0, false),
        col("Storey", 14.0, false),
        col("Length (m)", 11.0, true),
        col("gk (kN/m)", 11.0, true),
        col("qk (kN/m)", 11.0, true),
        col("sk (kN/m)", 11.0, true),
        col("Ed (kN/m)", 13.0, true),
        col("Note", 30.0, false),
    ];
    let o = |v: Option<f64>| v.map_or("—".to_string(), |x| comma(x, 2));
    let mut rows = vec![];
    for (kind, list) in [
        (statics::LineKind::Wall, &td.walls),
        (statics::LineKind::Beam, &td.beams),
        (statics::LineKind::Lintel, &td.lintels),
        (statics::LineKind::Footing, &td.footings),
    ] {
        if list.is_empty() {
            continue;
        }
        for r in list {
            let mut note = r.notes.join("; ");
            if r.kind == statics::LineKind::Footing && r.width > 0.0 {
                let sum = r.base.g + r.base.q.unwrap_or(0.0) + r.base.s.unwrap_or(0.0);
                note = format!("σ = {} kPa (charakt.)", comma(sum / r.width, 1));
            }
            rows.push(Row {
                id: r.id,
                cells: vec![
                    kind.label().to_string(),
                    r.name.clone(),
                    r.storey.clone(),
                    comma(r.length, 2),
                    comma(r.base.g, 2),
                    o(r.base.q),
                    o(r.base.s),
                    r.base
                        .design(&t, &cat, snow)
                        .map_or_else(|| "doplní sa z normy".to_string(), |d| comma(d, 2)),
                    note,
                ],
                group: false,
            });
        }
    }
    let listed = rows.iter().filter(|r| !r.group).count();
    Schedule {
        category: creabim_core::ScheduleCategory::LoadList,
        columns,
        listed,
        rows,
        totals: vec![],
        above_totals: if td.sk.is_some() {
            vec![vec![format!(
                "{} sk = {} kN/m², {} {} m n. m.",
                tr("Snow on the ground"),
                comma(td.sk.unwrap_or(0.0), 2),
                tr("altitude"),
                comma(td.altitude, 0)
            )]]
        } else {
            vec![]
        },
    }
}

/// The statics' green, for the load areas.
pub const LOAD_GREEN: [f32; 3] = [0.10, 0.55, 0.25];

/// The load areas of the slabs and roofs carried by the walls of
/// `level`: the lines where two supports' shares meet, dashed, and each
/// share's support and area written in its middle.
pub fn plan_items(
    model: &Model,
    level: creabim_core::ElementId,
    mm: f64,
) -> Vec<crate::plan::PlanItem> {
    use crate::plan::PlanItem;
    use creabim_core::ElementKind;
    let td = statics::take_down(model, &settings(model), &tables(model));
    let on_level = |id: creabim_core::ElementId| match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Wall(w)) => w.level == level,
        Some(ElementKind::Beam(b)) => b.level == level,
        _ => false,
    };
    let name = |id: creabim_core::ElementId| {
        td.rows()
            .find(|r| r.id == id)
            .map(|r| r.name.clone())
            .unwrap_or_default()
    };
    let mut out = vec![];
    for a in &td.areas {
        if !a.supports.iter().any(|s| on_level(s.0)) {
            continue;
        }
        for b in &a.bounds {
            out.push(PlanItem::Curve {
                id: a.id,
                points: b.clone(),
                rgb: LOAD_GREEN,
                dashed: true,
                width: 0.0,
            });
        }
        for (s, c) in a.supports.iter().zip(&a.centres) {
            out.push(PlanItem::Text {
                id: a.id,
                at: *c,
                text: format!("{} · {} m²", name(s.0), comma(s.1, 2)),
                size: 2.5,
                align: crate::paper::Anchor::Middle,
                mm,
                rgb: Some(LOAD_GREEN),
                bold: false,
            });
        }
    }
    out
}
