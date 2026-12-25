//! The floor build-ups of the underfloor heating (skladba podlahy) as
//! George's sample heating drawing carries them (vzor-VYK001, top right):
//! for each build-up the rooms with underfloor heating stand on, its
//! layers drawn as a section at 1:10, each in its material's hatch, and
//! numbered from the top with a list beside: "1. - material - (t mm)".
//! Drawn on paper (1 unit = 1 mm), y up.

use crate::paper::Anchor;
use crate::plan::{Pen, PlanItem, PlanView};
use creabim_core::assembly::assembly_of;
use creabim_core::words::tr;
use creabim_core::{polygon, ElementId, ElementKind, Hatch, Model};
use glam::DVec2;

const TITLE: f64 = 3.5;
const TEXT: f64 = 2.5;
const LINE: f64 = 3.6;
/// The section's width, mm on paper, and its scale: 1:10.
const WIDTH: f64 = 60.0;
const SCALE: f64 = 10.0;
/// Where the list of layers starts, right of the section, mm.
const LIST_AT: f64 = WIDTH + 18.0;

const EDGE: Pen = Pen::Drafted(creabim_core::LineLook {
    pen: creabim_core::LinePen::Thick,
    kind: creabim_core::LineType::Solid,
});
const THIN: Pen = Pen::Drafted(creabim_core::LineLook {
    pen: creabim_core::LinePen::Thin,
    kind: creabim_core::LineType::Solid,
});

/// One layer: its material (none for an air gap), its name, its
/// thickness, m, and its hatch.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub material: Option<ElementId>,
    pub name: String,
    pub thickness: f64,
    pub hatch: Hatch,
}

/// A build-up of the floors under rooms with underfloor heating, with
/// the rooms' numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildUp {
    pub assembly: ElementId,
    pub name: String,
    pub rooms: Vec<String>,
    /// From the top down.
    pub layers: Vec<Layer>,
}

/// The build-ups of the slabs under the rooms with underfloor heating,
/// each once, as the floor heating calculation finds them (the slab on
/// the room's storey under its point).
pub fn build_ups(model: &Model) -> Vec<BuildUp> {
    let mut out: Vec<BuildUp> = vec![];
    let mut rooms: Vec<(&creabim_core::Room, String)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Room(r) if r.ufh.is_some() && !r.unheated => Some((r, r.number.clone())),
            _ => None,
        })
        .collect();
    rooms.sort_by(|a, b| natural(&a.1, &b.1));
    for (r, number) in rooms {
        let Some(slab) = model.iter().find(|e| {
            matches!(&e.kind, ElementKind::Slab(s)
                if s.level == r.level && s.boundary.len() > 2 && polygon::contains(&s.boundary, r.at))
        }) else {
            continue;
        };
        let Some((ae, asm)) = assembly_of(model, slab) else {
            continue;
        };
        if let Some(b) = out.iter_mut().find(|b| b.assembly == ae.id) {
            if !b.rooms.contains(&number) {
                b.rooms.push(number);
            }
            continue;
        }
        let layers = asm
            .layers
            .iter()
            .filter(|l| l.thickness > 0.0)
            .map(|l| {
                let m = l.material.and_then(|m| model.get(m));
                let (name, hatch) = match m.map(|e| (&e.name, &e.kind)) {
                    Some((n, ElementKind::Material(mat))) => (tr(n.trim()), mat.hatch),
                    _ => (tr("Air gap"), Hatch::Empty),
                };
                Layer {
                    material: l.material,
                    name,
                    thickness: l.thickness,
                    hatch,
                }
            })
            .collect();
        out.push(BuildUp {
            assembly: ae.id,
            name: ae.name.clone(),
            rooms: vec![number],
            layers,
        });
    }
    out
}

/// Room numbers in their natural order: 1.2 before 1.10.
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| -> Vec<(u64, String)> {
        s.split(|c: char| !c.is_ascii_alphanumeric())
            .map(|p| (p.parse::<u64>().unwrap_or(u64::MAX), p.to_string()))
            .collect()
    };
    key(a).cmp(&key(b))
}

/// A layer's thickness as the list gives it: "(150 mm)", tenths where
/// it is thinner than a millimetre's whole.
fn mm(t: f64) -> String {
    let v = t * 1000.0;
    if (v - v.round()).abs() < 1e-6 {
        format!("{:.0} mm", v)
    } else {
        format!("{v:.1} mm").replace('.', ",")
    }
}

fn text(items: &mut Vec<PlanItem>, id: ElementId, at: DVec2, t: &str, size: f64, align: Anchor) {
    items.push(PlanItem::Text {
        id,
        at,
        text: t.to_string(),
        size,
        align,
        mm: 1.0,
        rgb: None,
        bold: false,
    });
}

fn line(items: &mut Vec<PlanItem>, id: ElementId, pen: Pen, a: DVec2, b: DVec2) {
    items.push(PlanItem::Line { id, pen, a, b });
}

pub fn drawing(view: ElementId, title: &str, model: &Model) -> PlanView {
    let mut items = vec![];
    let id = view;
    text(
        &mut items,
        id,
        DVec2::new(0.0, 2.0),
        &title.to_uppercase(),
        TITLE + 0.8,
        Anchor::Start,
    );
    let mut y = -4.0;
    let ups = build_ups(model);
    if ups.is_empty() {
        text(
            &mut items,
            id,
            DVec2::new(0.0, y - LINE),
            &tr("No rooms with underfloor heating on a slab with a build-up yet."),
            TEXT,
            Anchor::Start,
        );
    }
    for b in &ups {
        // its name and the rooms on it
        text(
            &mut items,
            id,
            DVec2::new(0.0, y - TITLE),
            &b.name,
            TITLE,
            Anchor::Start,
        );
        y -= TITLE + LINE;
        text(
            &mut items,
            id,
            DVec2::new(0.0, y - TEXT * 0.4),
            &format!("{}: {}", tr("Rooms"), b.rooms.join(", ")),
            TEXT,
            Anchor::Start,
        );
        y -= LINE + 2.0;
        // the section at 1:10, top down
        let top = y;
        let mut z = top;
        let mut mids = vec![];
        for l in &b.layers {
            let h = l.thickness * 1000.0 / SCALE;
            let lo = z - h;
            if h >= 0.5 {
                if l.hatch != Hatch::Empty {
                    items.push(PlanItem::Fill {
                        id: l.material.unwrap_or(view),
                        points: vec![
                            DVec2::new(0.0, lo),
                            DVec2::new(WIDTH, lo),
                            DVec2::new(WIDTH, z),
                            DVec2::new(0.0, z),
                        ],
                        hatch: l.hatch,
                        rgb: None,
                    });
                }
                line(
                    &mut items,
                    id,
                    THIN,
                    DVec2::new(0.0, lo),
                    DVec2::new(WIDTH, lo),
                );
            } else {
                // a foil: one line where it lies
                line(
                    &mut items,
                    id,
                    EDGE,
                    DVec2::new(0.0, lo),
                    DVec2::new(WIDTH, lo),
                );
            }
            mids.push((z + lo) / 2.0);
            z = lo;
        }
        // the outline
        for (a, c) in [
            (DVec2::new(0.0, top), DVec2::new(WIDTH, top)),
            (DVec2::new(WIDTH, top), DVec2::new(WIDTH, z)),
            (DVec2::new(WIDTH, z), DVec2::new(0.0, z)),
            (DVec2::new(0.0, z), DVec2::new(0.0, top)),
        ] {
            line(&mut items, id, EDGE, a, c);
        }
        // the numbers: a leader from each layer out to its number, the
        // numbers spread a line apart, then the list
        let n = mids.len();
        let mut at: Vec<f64> = mids.clone();
        for i in 1..n {
            if at[i] > at[i - 1] - LINE {
                at[i] = at[i - 1] - LINE;
            }
        }
        // keep the column centred on the section where it can
        let shift = if n > 0 {
            let want = (mids[0] + mids[n - 1]) / 2.0;
            let have = (at[0] + at[n - 1]) / 2.0;
            (want - have).max(0.0).min(top - at[0])
        } else {
            0.0
        };
        for (i, (m, a)) in mids.iter().zip(&at).enumerate() {
            let a = a + shift;
            let p = DVec2::new(WIDTH * 0.8, *m);
            items.push(PlanItem::Arc {
                id,
                pen: EDGE,
                center: p,
                radius: 0.4,
                start: 0.0,
                end: std::f64::consts::TAU,
            });
            line(&mut items, id, THIN, p, DVec2::new(WIDTH + 4.0, a));
            line(
                &mut items,
                id,
                THIN,
                DVec2::new(WIDTH + 4.0, a),
                DVec2::new(WIDTH + 10.0, a),
            );
            text(
                &mut items,
                id,
                DVec2::new(WIDTH + 11.0, a - TEXT * 0.35),
                &format!("{}", i + 1),
                TEXT,
                Anchor::Start,
            );
            let l = &b.layers[i];
            text(
                &mut items,
                id,
                DVec2::new(LIST_AT, a - TEXT * 0.35),
                &format!("{}. - {} - ({})", i + 1, l.name, mm(l.thickness)),
                TEXT,
                Anchor::Start,
            );
        }
        let low = at.last().map_or(z, |a| (a + shift).min(z));
        // the total
        let total: f64 = b.layers.iter().map(|l| l.thickness).sum();
        text(
            &mut items,
            id,
            DVec2::new(LIST_AT, low - LINE - TEXT * 0.35),
            &format!("{} {}", tr("Total"), mm(total)),
            TEXT,
            Anchor::Start,
        );
        y = low - 2.0 * LINE - 6.0;
    }
    PlanView { items }
}

/// The same as a table: each build-up's layers by number.
pub fn schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row, Schedule};
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let columns = vec![
        col("Build-up", 40.0, false),
        col("No.", 10.0, true),
        col("Layer", 70.0, false),
        col("Thickness mm", 20.0, true),
    ];
    let mut rows = vec![];
    for b in build_ups(model) {
        for (i, l) in b.layers.iter().enumerate() {
            rows.push(Row {
                id: l.material.unwrap_or(b.assembly),
                cells: vec![
                    if i == 0 {
                        b.name.clone()
                    } else {
                        String::new()
                    },
                    format!("{}", i + 1),
                    l.name.clone(),
                    mm(l.thickness).trim_end_matches(" mm").to_string(),
                ],
                group: false,
            });
        }
    }
    let listed = rows.len();
    Schedule {
        category: creabim_core::ScheduleCategory::FloorBuildUps,
        columns,
        rows,
        totals: vec![],
        listed,
        above_totals: vec![],
    }
}
