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
        .map(|(_, p)| statics::project_tables(&p.fire_params))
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

/// The roof trusses' reactions (George 2026-12-06): one row a support,
/// each truss's mark, kind and length on its first; characteristic kN by
/// load case, the design value once the norm's factors are in.
pub fn truss_schedule(model: &Model) -> Schedule {
    use creabim_core::truss::{SupportKind, TrussKind};
    use creabim_core::words::tr;
    let s = settings(model);
    let t = tables(model);
    let td = statics::take_down(model, &s, &t);
    let snow = if td.altitude > 1000.0 {
        "snow_above_1000"
    } else {
        "snow_up_to_1000"
    };
    let columns = vec![
        col("Truss", 12.0, false),
        col("Kind", 16.0, false),
        col("Length (m)", 11.0, true),
        col("Height (m)", 11.0, true),
        col("Support", 22.0, false),
        col("At (m)", 9.0, true),
        col("Gk (kN)", 10.0, true),
        col("Qk (kN)", 10.0, true),
        col("Sk (kN)", 10.0, true),
        col("Wk (kN)", 14.0, true),
        col("Ed (kN)", 14.0, true),
        col("Note", 30.0, false),
    ];
    let o = |v: Option<f64>| v.map_or("—".to_string(), |x| comma(x, 2));
    let mut rows = vec![];
    for tr in &td.trusses {
        let kind = match tr.kind {
            TrussKind::Common => tr_("common"),
            TrussKind::Girder if tr.plies > 1 => format!("{} {}×", tr_("girder"), tr.plies),
            TrussKind::Girder => tr_("girder"),
            TrussKind::Jack => tr_("jack"),
            TrussKind::Hip => tr_("hip"),
        };
        let mut notes = tr.notes.clone();
        if !tr.own_source.is_empty() {
            notes.insert(0, format!("vl. tiaž {} kN ({})", o(tr.own), tr.own_source));
        }
        let n = tr.reactions.len().max(1);
        for k in 0..n {
            let r = tr.reactions.get(k);
            let first = k == 0;
            rows.push(Row {
                id: tr.id,
                cells: vec![
                    if first {
                        tr.name.clone()
                    } else {
                        String::new()
                    },
                    if first { kind.clone() } else { String::new() },
                    if first {
                        comma(tr.length, 2)
                    } else {
                        String::new()
                    },
                    if first {
                        comma(tr.height, 2)
                    } else {
                        String::new()
                    },
                    r.map_or("—".into(), |r| match r.kind {
                        SupportKind::Truss => format!("{} ({})", r.onto_name, tr_("girder")),
                        _ => r.onto_name.clone(),
                    }),
                    r.map_or(String::new(), |r| comma(r.t, 2)),
                    r.map_or("—".into(), |r| comma(r.r.g, 2)),
                    r.map_or("—".into(), |r| o(r.r.q)),
                    r.map_or("—".into(), |r| o(r.r.s)),
                    r.and_then(|r| r.wind).map_or_else(
                        || "doplní sa z normy".to_string(),
                        |w| format!("+{} / {}", comma(w.push, 2), comma(w.lift, 2)),
                    ),
                    r.and_then(|r| r.r.design(&t, "H", snow))
                        .map_or_else(|| "doplní sa z normy".to_string(), |d| comma(d, 2)),
                    if first {
                        notes.join("; ")
                    } else {
                        String::new()
                    },
                ],
                group: false,
            });
        }
    }
    let listed = rows.len();
    Schedule {
        category: creabim_core::ScheduleCategory::TrussReactions,
        columns,
        listed,
        rows,
        totals: vec![],
        above_totals: vec![vec![tr(
            "Characteristic reactions; two supports by statics, more as a continuous beam of one stiffness EI (stiffness method).",
        )]],
    }
}

fn tr_(s: &str) -> String {
    creabim_core::words::tr(s)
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
    // each truss's reactions at its supports on this level's walls
    for tr in &td.trusses {
        for r in &tr.reactions {
            if !on_level(r.onto) {
                continue;
            }
            // two short lines, so trusses a metre apart don't run into
            // each other: the truss, and what goes down into the support
            let up = glam::DVec2::new(0.0, 1.3 * mm);
            for (at, text) in [
                (r.at + up, tr.name.clone()),
                (
                    r.at - up,
                    format!(
                        "G {} / S {}{}",
                        comma(r.down.g, 1),
                        r.down.s.map_or("—".to_string(), |v| comma(v, 1)),
                        r.wind.map_or(String::new(), |w| format!(
                            " / W {} {}",
                            comma(w.push, 1),
                            comma(w.lift, 1)
                        ))
                    ),
                ),
            ] {
                out.push(PlanItem::Text {
                    id: tr.id,
                    at,
                    text,
                    size: 1.8,
                    align: crate::paper::Anchor::Middle,
                    mm,
                    rgb: Some(LOAD_GREEN),
                    bold: false,
                });
            }
        }
    }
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
