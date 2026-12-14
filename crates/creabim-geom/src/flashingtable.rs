//! The table of sheet-metal items (tabuľka klampiarskych prvkov) as
//! George's roof drawings carry it: a row for each item with its mark in
//! a circle, its drawn sign, its description, its developed width, its
//! length and its accessories counted; under the table the roof planes'
//! area, the covering, and the ridges' and hips' lengths. Drawn on paper
//! (1 unit = 1 mm), y up.

use crate::joinerylist::wrap;
use crate::paper::Anchor;
use crate::plan::{Pen, PlanItem, PlanView};
use creabim_core::flashing::{num, roof_figures, rows, Row, RowKind};
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;
use std::f64::consts::PI;

const TITLE: f64 = 5.0;
const TEXT: f64 = 2.5;
const LINE: f64 = 3.6;
const HEAD_ROW: f64 = 10.0;
/// The columns' widths, mm: mark, sign, description, r. š., length, note.
const COLS: [f64; 6] = [15.0, 38.0, 46.0, 12.0, 16.0, 52.0];
/// The least a row is tall: room for its sign.
const MIN_ROW: f64 = 30.0;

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

/// The words of a row's note column: each accessory with its count,
/// then the row's own note.
pub fn note_lines(r: &Row) -> Vec<String> {
    let mut out: Vec<String> = r
        .extras
        .iter()
        .map(|(what, n)| format!("{what} {n} ks"))
        .collect();
    if !r.note.is_empty() {
        out.push(r.note.clone());
    }
    out
}

pub fn drawing(view: ElementId, title: &str, model: &Model) -> PlanView {
    let mut items = vec![];
    let id = view;
    let width: f64 = COLS.iter().sum();
    let xs: Vec<f64> = COLS
        .iter()
        .scan(0.0, |x, w| {
            let at = *x;
            *x += w;
            Some(at)
        })
        .collect();
    let mid = |c: usize| xs[c] + COLS[c] / 2.0;
    text(
        &mut items,
        id,
        DVec2::new(0.0, 3.0),
        title,
        TITLE,
        Anchor::Start,
    );
    let top = 0.0;
    let mut y = top;
    // the heading
    let heads = [
        ("Ozn.\nna výk.", 0),
        ("Grafická značka", 1),
        ("Popis", 2),
        ("R.š.\n(mm)", 3),
        ("Dĺžka\n(m)", 4),
        ("Poznámka", 5),
    ];
    for (h, c) in heads {
        let lines: Vec<&str> = h.split('\n').collect();
        let mut ty = y - HEAD_ROW / 2.0 + (lines.len() as f64 - 1.0) * LINE / 2.0 - TEXT * 0.35;
        for l in lines {
            text(
                &mut items,
                id,
                DVec2::new(mid(c), ty),
                l,
                TEXT,
                Anchor::Middle,
            );
            ty -= LINE;
        }
    }
    y -= HEAD_ROW;
    let mut rule_at = vec![y];
    let rows = rows(model);
    for r in &rows {
        let desc = wrap(&r.description, COLS[2] - 3.0, TEXT);
        let notes: Vec<String> = note_lines(r)
            .iter()
            .flat_map(|n| wrap(n, COLS[5] - 4.0, TEXT))
            .collect();
        let tall = ((desc.len().max(notes.len()) as f64) * LINE + 6.0).max(MIN_ROW);
        let cy = y - tall / 2.0;
        // the mark in its circle
        items.push(PlanItem::Arc {
            id,
            pen: Pen::Projection,
            center: DVec2::new(mid(0), cy),
            radius: 5.0,
            start: 0.0,
            end: 2.0 * PI,
        });
        text(
            &mut items,
            id,
            DVec2::new(mid(0), cy - TEXT * 0.35),
            &r.mark,
            TEXT,
            Anchor::Middle,
        );
        sign(
            &mut items,
            id,
            r.kind,
            DVec2::new(mid(1), cy),
            COLS[1] - 6.0,
            tall - 6.0,
        );
        let mut ty = cy + (desc.len() as f64 - 1.0) * LINE / 2.0 - TEXT * 0.35;
        for l in &desc {
            text(
                &mut items,
                id,
                DVec2::new(mid(2), ty),
                l,
                TEXT,
                Anchor::Middle,
            );
            ty -= LINE;
        }
        text(
            &mut items,
            id,
            DVec2::new(mid(3), cy - TEXT * 0.35),
            &if r.pieces.is_some() {
                "-".to_string()
            } else {
                num(r.developed_mm)
            },
            TEXT,
            Anchor::Middle,
        );
        text(
            &mut items,
            id,
            DVec2::new(mid(4), cy - TEXT * 0.35),
            &length_cell(r),
            TEXT,
            Anchor::Middle,
        );
        let mut ty = cy + (notes.len() as f64 - 1.0) * LINE / 2.0 - TEXT * 0.35;
        for l in &notes {
            text(
                &mut items,
                id,
                DVec2::new(xs[5] + 3.0, ty),
                l,
                TEXT,
                Anchor::Start,
            );
            ty -= LINE;
        }
        y -= tall;
        rule_at.push(y);
    }
    if rows.is_empty() {
        y -= MIN_ROW / 2.0;
        text(
            &mut items,
            id,
            DVec2::new(width / 2.0, y),
            "Na streche zatiaľ nie sú žľaby ani zvody.",
            TEXT,
            Anchor::Middle,
        );
        y -= MIN_ROW / 2.0;
        rule_at.push(y);
    }
    // the frame: heavy outside, thin between rows and columns
    let bottom = y;
    for (a, b) in [
        (DVec2::new(0.0, top), DVec2::new(width, top)),
        (DVec2::new(0.0, bottom), DVec2::new(width, bottom)),
        (DVec2::new(0.0, top), DVec2::new(0.0, bottom)),
        (DVec2::new(width, top), DVec2::new(width, bottom)),
    ] {
        line(&mut items, id, Pen::Cut, a, b);
    }
    for (i, x) in xs.iter().enumerate().skip(1) {
        let _ = i;
        line(
            &mut items,
            id,
            Pen::Projection,
            DVec2::new(*x, top),
            DVec2::new(*x, bottom),
        );
    }
    for ry in rule_at.iter().filter(|r| (**r - bottom).abs() > 1e-9) {
        let pen = if (*ry - (top - HEAD_ROW)).abs() < 1e-9 {
            Pen::Cut
        } else {
            Pen::Projection
        };
        line(
            &mut items,
            id,
            pen,
            DVec2::new(0.0, *ry),
            DVec2::new(width, *ry),
        );
    }
    // the roof's figures under it
    y -= 6.0;
    let fig = roof_figures(model);
    let dot = |items: &mut Vec<PlanItem>, y: f64| {
        items.push(PlanItem::Arc {
            id,
            pen: Pen::Cut,
            center: DVec2::new(1.2, y + TEXT * 0.35),
            radius: 0.8,
            start: 0.0,
            end: 2.0 * PI,
        });
    };
    let m2 = |v: f64| format!("{v:.2}").replace('.', ",");
    if fig.area > 0.0 {
        dot(&mut items, y);
        text(
            &mut items,
            id,
            DVec2::new(4.0, y),
            &format!("Plocha strešných rovín S = {} m²", m2(fig.area)),
            TEXT + 0.5,
            Anchor::Start,
        );
        y -= LINE + 1.5;
    }
    for (what, a) in [
        ("Plocha zateplenia atiky – vertikálna", fig.parapet_faces),
        ("Plocha zateplenia atiky – horizontálna", fig.parapet_tops),
    ] {
        if a <= 0.0 {
            continue;
        }
        dot(&mut items, y);
        text(
            &mut items,
            id,
            DVec2::new(4.0, y),
            &format!("{what} S = {} m²", m2(a)),
            TEXT + 0.5,
            Anchor::Start,
        );
        y -= LINE + 1.5;
    }
    for c in coverings(model) {
        for (i, l) in wrap(&format!("Strešná krytina {c}"), width - 4.0, TEXT + 0.5)
            .iter()
            .enumerate()
        {
            if i == 0 {
                dot(&mut items, y);
            }
            text(
                &mut items,
                id,
                DVec2::new(4.0, y),
                l,
                TEXT + 0.5,
                Anchor::Start,
            );
            y -= LINE + 1.5;
        }
    }
    for (what, l) in [
        ("hrebeňa", fig.ridge),
        ("nárožia", fig.hip),
        ("úžľabia", fig.valley),
    ] {
        if l <= 0.0 {
            continue;
        }
        text(
            &mut items,
            id,
            DVec2::new(4.0, y),
            &format!("Celková dĺžka {what}"),
            TEXT + 0.5,
            Anchor::Start,
        );
        text(
            &mut items,
            id,
            DVec2::new(60.0, y),
            &format!("l = {} bm", m2(l)),
            TEXT + 0.5,
            Anchor::Start,
        );
        y -= LINE + 1.5;
    }
    // the pipes out through the roof, each with how far it stands out
    // over the covering, and the table's own notes (George's sample:
    // "O.K. Odvetranie kanalizačnej stúpačky 500 mm nad strechu")
    let notes: Vec<String> = vent_lines(model)
        .into_iter()
        .chain(own_notes(model, view))
        .collect();
    if !notes.is_empty() {
        y -= 3.0;
    }
    for n in notes {
        for l in wrap(&n, width - 4.0, TEXT + 0.5) {
            text(
                &mut items,
                id,
                DVec2::new(4.0, y),
                &l,
                TEXT + 0.5,
                Anchor::Start,
            );
            y -= LINE + 1.5;
        }
    }
    PlanView { items }
}

/// The lines of the pipes out through the roofs, alike ones once with
/// their count: what each vents, its label as the roof plan writes it
/// and its head, and how far the pipe stands out over the covering.
pub fn vent_lines(model: &Model) -> Vec<String> {
    let mut lines: Vec<(String, usize)> = vec![];
    for v in crate::tradepen::roof_vents(model) {
        let mut label = v.label.clone();
        if let Some(h) = &v.head {
            let plain = |t: &str| t.to_lowercase().replace(['-', ' '], "");
            if !plain(&label).contains(&plain(h)) {
                label = format!("{label} {h}");
            }
        }
        let line = format!(
            "{} ({label}) – potrubie vyvedené {} mm nad strešnú krytinu",
            v.purpose,
            (v.over_roof * 1000.0).round().max(0.0)
        );
        match lines.iter_mut().find(|(l, _)| *l == line) {
            Some((_, n)) => *n += 1,
            None => lines.push((line, 1)),
        }
    }
    lines
        .into_iter()
        .map(|(l, n)| if n > 1 { format!("{l}, {n} ks") } else { l })
        .collect()
}

/// The table's own notes, as its Properties keep them, those switched
/// off left out.
fn own_notes(model: &Model, view: ElementId) -> Vec<String> {
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return vec![];
    };
    v.notes
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !v.notes_off.iter().any(|o| o.trim() == *l))
        .map(str::to_string)
        .collect()
}

/// The note George's roof drawings carry under a tiled roof's table
/// (his sample, 2026-12-14).
pub const TILE_NOTE: &str =
    "! POZNÁMKA : Súčasťou strešnej krytiny musia byť škridle sneholamu, ako aj odvetracie škridle !";

/// A new table's view: with the note of a tiled roof when a roof is
/// covered with tiles.
pub fn new_view(model: &Model) -> creabim_core::View {
    let mut v = creabim_core::View::schedule(creabim_core::ScheduleCategory::FlashingTable);
    if coverings(model)
        .iter()
        .any(|c| c.to_lowercase().contains("škridl"))
    {
        v.notes = TILE_NOTE.to_string();
    }
    v
}

/// The roof plans of the architect's part: seen from above at a
/// building's scale, not the roof framing drawing, not a trade's.
fn is_roof_plan(v: &creabim_core::View) -> bool {
    matches!(v.kind, creabim_core::ViewKind::Plan { .. })
        && v.callout.is_none()
        && v.graphics.range.from_above
        && v.scale <= 150.0
        && v.trade.is_none()
        && !crate::krovplan::is_roof_framing(v)
}

/// The table of sheet-metal items for a project drawn before the roof
/// sheet got it (George 2026-12-14: "a aj do ASR strecha nám chýba"):
/// where the model has a roof and no such table yet, one is made and
/// laid on each sheet that holds the architect's roof plan, in a free
/// spot (a full sheet grows by an A4 width at a time, up to three).
/// Once made it is the designer's to move or take off a sheet; it is
/// never laid again.
pub fn roof_sheet_table(model: &Model) -> Option<creabim_core::Transaction> {
    use creabim_core::{Element, ScheduleCategory, Transaction, ViewKind};
    if !model.iter().any(|e| matches!(e.kind, ElementKind::Roof(_)))
        || model.iter().any(|e| {
            matches!(&e.kind, ElementKind::View(v)
                if matches!(v.kind, ViewKind::Schedule { category: ScheduleCategory::FlashingTable, .. }))
        })
    {
        return None;
    }
    let is_plan = |id: ElementId| matches!(model.get(id).map(|e| &e.kind), Some(ElementKind::View(v)) if is_roof_plan(v));
    let mut sheets: Vec<ElementId> = vec![];
    for e in model.iter() {
        if let ElementKind::Viewport(vp) = &e.kind {
            let architect = matches!(model.get(vp.sheet).map(|s| &s.kind),
                Some(ElementKind::Sheet(s)) if crate::coverpage::number_in(&s.number, "_ASR_"));
            if architect && is_plan(vp.view) && !sheets.contains(&vp.sheet) {
                sheets.push(vp.sheet);
            }
        }
    }
    if sheets.is_empty() {
        return None;
    }
    let mut m = model.clone();
    let table = Element::new(
        creabim_core::words::tr("Table of sheet-metal items"),
        ElementKind::View(new_view(model)),
    );
    let id = table.id;
    let mut tx = Transaction::new("Table of sheet-metal items");
    Transaction::new("one")
        .insert(table.clone())
        .apply(&mut m)
        .ok()?;
    tx = tx.insert(table);
    for sheet in sheets {
        let mut at = crate::sheet::free_spot_in(&m, sheet, id);
        let mut grown = 0;
        while at.is_none() && grown < 3 {
            let Some(old) = m.get(sheet).cloned() else {
                break;
            };
            let mut now = old.clone();
            if let ElementKind::Sheet(s) = &mut now.kind {
                s.width += 210.0;
            }
            Transaction::new("one")
                .replace(old.clone(), now.clone())
                .apply(&mut m)
                .ok()?;
            tx = tx.replace(old, now);
            grown += 1;
            at = crate::sheet::free_spot_in(&m, sheet, id);
        }
        let at = at.unwrap_or_else(|| crate::sheet::free_spot(&m, sheet, id));
        let vp = Element::new(
            "Viewport",
            ElementKind::Viewport(crate::sheet::new_viewport(&m, sheet, id, at)),
        );
        Transaction::new("one")
            .insert(vp.clone())
            .apply(&mut m)
            .ok()?;
        tx = tx.insert(vp);
    }
    Some(tx)
}

/// The length column: metres, or pieces for what is counted so.
fn length_cell(r: &Row) -> String {
    match r.pieces {
        Some(n) => format!("{n} ks"),
        None => format!("{:.3}", r.length).replace('.', ","),
    }
}

/// What the roofs are covered with: each roof's top layer's material
/// (or the roof's own material), each name once.
pub fn coverings(model: &Model) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for e in model.iter() {
        let ElementKind::Roof(r) = &e.kind else {
            continue;
        };
        let top = r
            .assembly
            .and_then(|a| match &model.get(a)?.kind {
                ElementKind::Assembly(a) => a.layers.iter().find_map(|l| l.material),
                _ => None,
            })
            .or(r.material);
        let Some(name) = top.and_then(|m| model.get(m)).map(|m| m.name.clone()) else {
            continue;
        };
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The drawn sign of a row's item, fitted in a `w` × `h` box round `c`.
fn sign(items: &mut Vec<PlanItem>, id: ElementId, kind: RowKind, c: DVec2, w: f64, h: f64) {
    let pen = Pen::Projection;
    let mut l = |a: DVec2, b: DVec2| line(items, id, pen, a, b);
    match kind {
        RowKind::GutterHalfRound | RowKind::GutterSquare => {
            // the section across the gutter, its bead at the front and
            // the hook's back
            let r = (w.min(h) * 0.3).min(8.0);
            let o = c + DVec2::new(0.0, r * 0.4);
            if kind == RowKind::GutterHalfRound {
                let n = 16;
                let pts: Vec<DVec2> = (0..=n)
                    .map(|i| o + DVec2::from_angle(PI + PI * i as f64 / n as f64) * r)
                    .collect();
                for s in pts.windows(2) {
                    l(s[0], s[1]);
                }
            } else {
                let pts = [
                    o + DVec2::new(-r, 0.0),
                    o + DVec2::new(-r, -1.6 * r),
                    o + DVec2::new(r, -1.6 * r),
                    o + DVec2::new(r, 0.0),
                ];
                for s in pts.windows(2) {
                    l(s[0], s[1]);
                }
            }
            // the back edge turned up and the hook over it
            l(o + DVec2::new(r, 0.0), o + DVec2::new(r, r * 0.5));
            l(
                o + DVec2::new(r, r * 0.5),
                o + DVec2::new(r + r * 0.4, r * 0.5),
            );
            items.push(PlanItem::Arc {
                id,
                pen,
                center: o + DVec2::new(-r - 0.8, 0.0),
                radius: 0.8,
                start: 0.0,
                end: 2.0 * PI,
            });
        }
        RowKind::DownpipeRound | RowKind::DownpipeSquare => {
            // a downpipe with its offset (two elbows) under the outlet
            let t = (w * 0.12).clamp(2.5, 4.5);
            let top = c.y + h / 2.0;
            let bot = c.y - h / 2.0;
            let x0 = c.x - w * 0.2;
            let x1 = c.x + w * 0.2;
            let y1 = top - h * 0.2;
            let y2 = y1 - (x1 - x0);
            for side in [-t / 2.0, t / 2.0] {
                l(DVec2::new(x0 + side, top), DVec2::new(x0 + side, y1));
                l(DVec2::new(x0 + side, y1), DVec2::new(x1 + side, y2));
                l(DVec2::new(x1 + side, y2), DVec2::new(x1 + side, bot));
            }
            if kind == RowKind::DownpipeRound {
                // the round top seen as an ellipse, flattened to a ring
                let n = 12;
                let pts: Vec<DVec2> = (0..=n)
                    .map(|i| {
                        let a = 2.0 * PI * i as f64 / n as f64;
                        DVec2::new(x0 + a.cos() * t / 2.0, top + a.sin() * t / 5.0)
                    })
                    .collect();
                for s in pts.windows(2) {
                    l(s[0], s[1]);
                }
            } else {
                l(DVec2::new(x0 - t / 2.0, top), DVec2::new(x0 + t / 2.0, top));
            }
            // a clamp on the pipe
            l(
                DVec2::new(x1 - t / 2.0 - 0.8, bot + h * 0.25),
                DVec2::new(x1 + t / 2.0 + 0.8, bot + h * 0.25),
            );
        }
        RowKind::Capping => {
            // the capping across the parapet: legs, drips, top in a fall
            let hw = (w * 0.3).min(9.0);
            let lg = (h * 0.3).min(4.0);
            let (a, b) = (
                c + DVec2::new(-hw, lg * 0.5 + 0.8),
                c + DVec2::new(hw, lg * 0.5),
            );
            polyline(
                &mut l,
                &[
                    a + DVec2::new(-1.2, -lg - 0.8),
                    a + DVec2::new(0.0, -lg),
                    a,
                    b,
                    b + DVec2::new(0.0, -lg),
                    b + DVec2::new(1.2, -lg - 0.8),
                ],
            );
        }
        RowKind::CornerStrip => {
            // a strip folded into the corner of parapet and roof
            let s = (w.min(h) * 0.35).min(6.0);
            polyline(
                &mut l,
                &[
                    c + DVec2::new(-s / 2.0, s / 2.0),
                    c + DVec2::new(-s / 2.0, -s / 2.0),
                    c + DVec2::new(s / 2.0, -s / 2.0),
                ],
            );
        }
        RowKind::Chimney => {
            // the chimney's foot and the flashing round it on the roof
            let s = (w.min(h) * 0.3).min(5.0);
            let r = |k: f64| {
                [
                    c + DVec2::new(-k, -k),
                    c + DVec2::new(k, -k),
                    c + DVec2::new(k, k),
                    c + DVec2::new(-k, k),
                    c + DVec2::new(-k, -k),
                ]
            };
            polyline(&mut l, &r(s));
            polyline(&mut l, &r(s * 1.5));
        }
        RowKind::Outlet => {
            // the outlet's bowl in plan: a ring with its grate
            let r = (w.min(h) * 0.25).min(4.0);
            for k in [r, r * 0.55] {
                let n = 20;
                let pts: Vec<DVec2> = (0..=n)
                    .map(|i| c + DVec2::from_angle(2.0 * PI * i as f64 / n as f64) * k)
                    .collect();
                polyline(&mut l, &pts);
            }
            l(c - DVec2::X * r * 0.55, c + DVec2::X * r * 0.55);
            l(c - DVec2::Y * r * 0.55, c + DVec2::Y * r * 0.55);
        }
        RowKind::Sill => {
            // the sill across: under the frame, its slope, the drip
            let hw = (w * 0.3).min(9.0);
            let k = (h * 0.15).min(2.0);
            polyline(
                &mut l,
                &[
                    c + DVec2::new(-hw, k * 2.0),
                    c + DVec2::new(-hw, k),
                    c + DVec2::new(hw, -k),
                    c + DVec2::new(hw, -k * 3.0),
                ],
            );
        }
    }
}

fn polyline(l: &mut impl FnMut(DVec2, DVec2), pts: &[DVec2]) {
    for s in pts.windows(2) {
        l(s[0], s[1]);
    }
}

/// The table as a spreadsheet, for the schedule pane: a row an item.
pub fn schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row as SRow, Schedule};
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let columns = vec![
        col("Mark", 14.0, false),
        col("Description", 70.0, false),
        col("Developed width mm", 18.0, true),
        col("Length m", 16.0, true),
        col("Note", 60.0, false),
    ];
    let rows: Vec<SRow> = rows(model)
        .into_iter()
        .map(|r| SRow {
            id: r.members.first().copied().unwrap_or(ElementId::NIL),
            cells: vec![
                r.mark.clone(),
                r.description.clone(),
                num(r.developed_mm),
                length_cell(&r),
                note_lines(&r).join(", "),
            ],
            group: false,
        })
        .collect();
    let listed = rows.len();
    Schedule {
        category: creabim_core::ScheduleCategory::FlashingTable,
        columns,
        rows,
        totals: vec![],
        listed,
        above_totals: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Document, ScheduleCategory, Transaction, ViewKind};

    fn is_table(e: &creabim_core::Element) -> bool {
        matches!(&e.kind, ElementKind::View(v)
            if matches!(v.kind, ViewKind::Schedule { category: ScheduleCategory::FlashingTable, .. }))
    }

    fn roof_sheet(m: &Model) -> ElementId {
        m.iter()
            .find(|e| matches!(&e.kind, ElementKind::Sheet(s) if s.number.ends_with("_VYS")))
            .map(|e| e.id)
            .expect("a roof sheet")
    }

    fn on_sheet(m: &Model, sheet: ElementId) -> usize {
        m.iter()
            .filter(|e| match &e.kind {
                ElementKind::Viewport(vp) => {
                    vp.sheet == sheet && m.get(vp.view).is_some_and(is_table)
                }
                _ => false,
            })
            .count()
    }

    #[test]
    fn the_roof_sheet_carries_the_table_of_sheet_metal_items() {
        // a new drawing set lays it beside the roof plan
        let mut doc = Document::from_model(creabim_core::sample::layered_house());
        let (tx, _) = crate::docset::drawing_set(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        let sheet = roof_sheet(doc.model());
        assert_eq!(on_sheet(doc.model(), sheet), 1);
        assert!(roof_sheet_table(doc.model()).is_none());
        // a project whose roof sheet was made before the table: laid on
        // it once when opened
        let gone: Vec<ElementId> = doc
            .model()
            .iter()
            .filter(|e| is_table(e))
            .map(|e| e.id)
            .collect();
        let tx = Transaction::new("t").remove_all_cascade(doc.model(), &gone);
        doc.commit(tx).unwrap();
        assert_eq!(on_sheet(doc.model(), sheet), 0);
        let tx = roof_sheet_table(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        assert_eq!(on_sheet(doc.model(), sheet), 1);
        assert!(roof_sheet_table(doc.model()).is_none());
        // its notes: the roof's figures under it
        let table = doc.model().iter().find(|e| is_table(e)).unwrap().id;
        let d = drawing(table, "T", doc.model());
        let texts: Vec<String> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts
                .iter()
                .any(|t| t.starts_with("Plocha strešných rovín")),
            "{texts:?}"
        );
        assert!(texts.iter().any(|t| t.starts_with("Celková dĺžka hrebeňa")));
    }
}
