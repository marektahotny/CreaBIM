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
/// The same of an outer sill, low and wide: each size has its row, so
/// they are kept short.
const MIN_SILL_ROW: f64 = 18.0;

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
        let mut ty = y - HEAD_ROW / 2.0 + (lines.len() as f64 - 1.0) * LINE / 2.0;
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
        let least = if r.kind == RowKind::Sill {
            MIN_SILL_ROW
        } else {
            MIN_ROW
        };
        let tall = ((desc.len().max(notes.len()) as f64) * LINE + 6.0).max(least);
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
            DVec2::new(mid(0), cy),
            &r.mark,
            TEXT,
            Anchor::Middle,
        );
        sign(
            &mut items,
            id,
            r,
            DVec2::new(mid(1), cy),
            COLS[1] - 6.0,
            tall - 6.0,
        );
        let mut ty = cy + (desc.len() as f64 - 1.0) * LINE / 2.0;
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
            DVec2::new(mid(3), cy),
            &if r.pieces.is_some() || r.developed_mm <= 0.0 {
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
            DVec2::new(mid(4), cy),
            &length_cell(r),
            TEXT,
            Anchor::Middle,
        );
        let mut ty = cy + (notes.len() as f64 - 1.0) * LINE / 2.0;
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
            center: DVec2::new(1.2, y),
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

/// The tables of sheet-metal items that reach down into their sheet's
/// title block, raised clear of it where the sheet has room over them:
/// a table grows with its rows, and since each size of outer sill has
/// its own (George 2026-12-23) one laid before may no longer fit.
pub fn clear_of_title_block(model: &Model) -> Option<creabim_core::Transaction> {
    use creabim_core::{ScheduleCategory, Transaction, ViewKind};
    /// What is left free round the table, mm.
    const GAP: f64 = 4.0;
    let over = |a: (DVec2, DVec2), b: (DVec2, DVec2)| {
        a.0.x < b.1.x && a.1.x > b.0.x && a.0.y < b.1.y && a.1.y > b.0.y
    };
    let mut tx = Transaction::new("Table of sheet-metal items");
    for e in model.iter() {
        let ElementKind::Viewport(vp) = &e.kind else {
            continue;
        };
        let is_table = matches!(model.get(vp.view).map(|v| &v.kind),
            Some(ElementKind::View(v)) if matches!(v.kind,
                ViewKind::Schedule { category: ScheduleCategory::FlashingTable, .. }));
        let Some(s) = crate::sheet::sheet_of(model, vp.sheet).filter(|_| is_table) else {
            continue;
        };
        let mut only = |v: ElementId| {
            (v == vp.view)
                .then(|| crate::section::view_drawing(model, v))
                .flatten()
        };
        let Some(table) = crate::sheet::placed_views(model, vp.sheet, &mut only)
            .into_iter()
            .find(|p| p.viewport == e.id)
            .map(|p| p.bounds)
        else {
            continue;
        };
        let block = crate::sheet::title_block_bounds(model, s);
        if !over(table, block) {
            continue;
        }
        let up = DVec2::new(0.0, block.1.y + GAP - table.0.y);
        let raised = (table.0 + up, table.1 + up);
        let mut all = |v: ElementId| crate::section::view_drawing(model, v);
        if raised.1.y > s.height - crate::sheet::MARGIN - GAP
            || crate::sheet::placed_views(model, vp.sheet, &mut all)
                .iter()
                .any(|p| p.viewport != e.id && over(raised, p.bounds))
        {
            continue;
        }
        let mut now = e.clone();
        if let ElementKind::Viewport(vp) = &mut now.kind {
            vp.center += up;
        }
        tx = tx.replace(e.clone(), now);
    }
    (!tx.ops.is_empty()).then_some(tx)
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

/// The way into the paper the signs are drawn along (an oblique view,
/// the front true to shape, as George's sample draws its items).
const BACK: DVec2 = DVec2::new(0.819_152, 0.573_576);

/// The points of an arc round `c`, radius `r`, from angle `a0` to `a1`.
fn arc(c: DVec2, r: DVec2, a0: f64, a1: f64, n: usize) -> Vec<DVec2> {
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f64 / n as f64;
            c + DVec2::new(a.cos() * r.x, a.sin() * r.y)
        })
        .collect()
}

/// The line `pts` moved sideways by `by` (left of its way positive),
/// its corners mitred.
fn offset(pts: &[DVec2], by: f64) -> Vec<DVec2> {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let d0 = if i > 0 {
                (pts[i] - pts[i - 1]).normalize_or_zero()
            } else {
                (pts[1] - pts[0]).normalize_or_zero()
            };
            let d1 = if i + 1 < n {
                (pts[i + 1] - pts[i]).normalize_or_zero()
            } else {
                d0
            };
            let m = (d0.perp() + d1.perp()).normalize_or_zero();
            let k = m.dot(d0.perp()).max(0.3);
            pts[i] + m * by / k
        })
        .collect()
}

use creabim_core::flashing::{SILL_NOSE as SILL_DOWN, SILL_UP};

/// The drawn sign of a row's item, in an oblique view like the signs of
/// George's sample (2026-12-14: "nevieš spraviť krajší 3D pohľad?"),
/// fitted in a `w` × `h` box round `c`.
fn sign(items: &mut Vec<PlanItem>, id: ElementId, row: &Row, c: DVec2, w: f64, h: f64) {
    let kind = row.kind;
    let mut hidden: Vec<(DVec2, DVec2)> = vec![];
    {
        let pen = Pen::Projection;
        let mut l = |a: DVec2, b: DVec2| line(items, id, pen, a, b);
        match kind {
            RowKind::GutterHalfRound | RowKind::GutterSquare => {
                // the gutter's front end true to shape, running back up
                // to the right, its bead at the front edge, a hook round it
                let r = (w * 0.17).min(h * 0.3);
                let len = BACK * (w * 0.62);
                let o = c - len / 2.0 + DVec2::new(0.0, r * 0.2);
                let bead = r * 0.16;
                let back_top = o + DVec2::new(r, r * 0.35);
                if kind == RowKind::GutterHalfRound {
                    let front = arc(o, DVec2::splat(r), PI, 2.0 * PI, 24);
                    polyline(&mut l, &front);
                    // the outline underneath, where the trough turns away
                    let n = DVec2::new(BACK.y, -BACK.x);
                    let low = o + n * r;
                    l(low, low + len);
                    let a_low = n.y.atan2(n.x) + 2.0 * PI;
                    polyline(&mut l, &arc(o + len, DVec2::splat(r), a_low, 2.0 * PI, 12));
                } else {
                    let d = r * 1.2;
                    let (lt, lb, rb, rt) = (
                        o + DVec2::new(-r, 0.0),
                        o + DVec2::new(-r, -d),
                        o + DVec2::new(r, -d),
                        o + DVec2::new(r, 0.0),
                    );
                    polyline(&mut l, &[lt, lb, rb, rt]);
                    l(lb, lb + len);
                    l(rb, rb + len);
                    polyline(&mut l, &[lb + len, rb + len, rt + len]);
                }
                // the front edge's bead and the back edge turned up
                items_ring(&mut l, o + DVec2::new(-r - bead, 0.0), bead);
                let rim = o + DVec2::new(-r - bead, bead);
                l(rim, rim + len);
                l(o + DVec2::new(r, 0.0), back_top);
                l(back_top, back_top + len);
                l(o + DVec2::new(r, 0.0) + len, back_top + len);
            }
            RowKind::DownpipeRound | RowKind::DownpipeSquare => {
                // the pipe from the outlet with its offset (two elbows),
                // then down the wall in a clamp, its socket at the foot
                let t = (w * 0.13).clamp(2.5, 4.6);
                let top = c.y + h / 2.0 - t * 0.3;
                let bot = c.y - h / 2.0;
                let x0 = c.x - w * 0.2;
                let x1 = c.x + w * 0.18;
                let y1 = top - h * 0.18;
                let y2 = y1 - (x1 - x0) * 1.1;
                let axis = [
                    DVec2::new(x0, top),
                    DVec2::new(x0, y1),
                    DVec2::new(x1, y2),
                    DVec2::new(x1, bot),
                ];
                let a = offset(&axis, t / 2.0);
                let b = offset(&axis, -t / 2.0);
                polyline(&mut l, &a);
                polyline(&mut l, &b);
                let ry = t * 0.22;
                if kind == RowKind::DownpipeRound {
                    // the open top, and each elbow's seam round the front
                    polyline(
                        &mut l,
                        &arc(axis[0], DVec2::new(t / 2.0, ry), 0.0, 2.0 * PI, 20),
                    );
                    for k in [1, 2] {
                        l(a[k], b[k]);
                    }
                } else {
                    // the square top seen from above and in front
                    let s = BACK * (t * 0.45);
                    polyline(&mut l, &[a[0], b[0], b[0] + s, a[0] + s, a[0]]);
                    for k in [1, 2] {
                        l(a[k], b[k]);
                    }
                }
                // a clamp round it on the wall and the socket of the foot
                let band = |y: f64, l: &mut dyn FnMut(DVec2, DVec2)| {
                    let (p, q) = (DVec2::new(x1 - t / 2.0, y), DVec2::new(x1 + t / 2.0, y));
                    l(p, q);
                    l(p - DVec2::new(0.0, 0.8), q - DVec2::new(0.0, 0.8));
                    l(q - DVec2::new(0.0, 0.4), q + DVec2::new(t * 0.6, -0.4));
                };
                band(y2 - (y2 - bot) * 0.35, &mut l);
                if kind == RowKind::DownpipeRound {
                    polyline(
                        &mut l,
                        &arc(
                            DVec2::new(x1, bot),
                            DVec2::new(t / 2.0, ry),
                            PI,
                            2.0 * PI,
                            12,
                        ),
                    );
                }
            }
            RowKind::Sill => {
                // the sill across, folds to scale: up under the frame,
                // in its fall across the depth, down over the facade
                // (George 2026-12-14: "sprav tu aj reálne záhyby")
                let depth = (row.developed_mm - creabim_core::flashing::SILL_EDGES).max(50.0);
                let fall = depth * 0.08;
                let span = depth;
                let k = (w * 0.62 / span).min(h * 0.45 / (SILL_UP + fall + SILL_DOWN));
                let ext = BACK * (w * 0.28);
                let o = c - ext / 2.0
                    + DVec2::new(
                        -span * k / 2.0,
                        (SILL_UP + fall + SILL_DOWN) * k / 2.0 - SILL_UP * k,
                    );
                let p = |x: f64, y: f64| o + DVec2::new(x, y) * k;
                // the nose rounded over at the front edge (the sellers'
                // "kulaté zakončení nosu")
                let rn = (SILL_DOWN * 0.2).min(depth * 0.1);
                let mut profile = vec![p(0.0, SILL_UP), p(0.0, 0.0)];
                let centre = (depth - rn, -fall * (depth - rn) / depth - rn);
                for i in 0..=8 {
                    let a = PI / 2.0 - PI / 2.0 * i as f64 / 8.0;
                    profile.push(p(centre.0 + rn * a.cos(), centre.1 + rn * a.sin()));
                }
                profile.push(p(depth, -fall - SILL_DOWN));
                polyline(&mut l, &profile);
                let back: Vec<DVec2> = profile.iter().map(|q| *q + ext).collect();
                polyline(&mut l, &back);
                let n = profile.len();
                for q in [profile[0], profile[1], profile[2], profile[n - 1]] {
                    l(q, q + ext);
                }
                // the frame's foot over it and the facade under it,
                // dashed (the sill reaches 40 mm past the facade)
                let f = profile[0];
                hidden.push((f + DVec2::new(0.0, 1.0), f + DVec2::new(0.0, h * 0.3)));
                let x = depth - 40.0;
                let face = p(x, -fall * x / depth);
                hidden.push((face - DVec2::new(0.0, 1.0), face - DVec2::new(0.0, h * 0.3)));
            }
            RowKind::Capping => {
                // the capping across the parapet, drawn along it
                let hw = (w * 0.28).min(9.0);
                let lg = (h * 0.3).min(5.0);
                let ext = BACK * (w * 0.22);
                let o = c - ext / 2.0;
                let (a, b) = (
                    o + DVec2::new(-hw, lg * 0.5 + 1.0),
                    o + DVec2::new(hw, lg * 0.5),
                );
                let profile = [
                    a + DVec2::new(-1.4, -lg - 0.9),
                    a + DVec2::new(0.0, -lg),
                    a,
                    b,
                    b + DVec2::new(0.0, -lg),
                    b + DVec2::new(1.4, -lg - 0.9),
                ];
                polyline(&mut l, &profile);
                let back: Vec<DVec2> = profile[2..].iter().map(|q| *q + ext).collect();
                polyline(&mut l, &back);
                for q in &profile[2..] {
                    l(*q, *q + ext);
                }
            }
            RowKind::CornerStrip => {
                // a strip folded into the corner of parapet and roof
                let s = (w.min(h) * 0.35).min(6.0);
                let ext = BACK * (w * 0.25);
                let o = c - ext / 2.0;
                let profile = [
                    o + DVec2::new(-s / 2.0, s / 2.0),
                    o + DVec2::new(-s / 2.0, -s / 2.0),
                    o + DVec2::new(s / 2.0, -s / 2.0),
                ];
                polyline(&mut l, &profile);
                let back: Vec<DVec2> = profile.iter().map(|q| *q + ext).collect();
                polyline(&mut l, &back);
                for q in &profile {
                    l(*q, *q + ext);
                }
            }
            RowKind::Chimney => {
                // the chimney standing out of the roof, the flashing's
                // apron round its foot and its upstand on its faces
                let s = (w * 0.22).min(h * 0.35);
                let dep = BACK * (s * 0.7);
                let foot = c + DVec2::new(-s * 0.3, -h * 0.18);
                let hgt = h * 0.5;
                let (f0, f1) = (foot, foot + DVec2::new(s, 0.0));
                polyline(
                    &mut l,
                    &[
                        f0,
                        f1,
                        f1 + DVec2::new(0.0, hgt),
                        f0 + DVec2::new(0.0, hgt),
                        f0,
                    ],
                );
                let (t0, t1) = (f0 + DVec2::new(0.0, hgt), f1 + DVec2::new(0.0, hgt));
                polyline(&mut l, &[t0, t0 + dep, t1 + dep, t1]);
                polyline(&mut l, &[f1, f1 + dep, t1 + dep]);
                // the upstand on the faces
                let up = hgt * 0.22;
                polyline(
                    &mut l,
                    &[
                        f0 + DVec2::new(0.0, up),
                        f1 + DVec2::new(0.0, up),
                        f1 + dep + DVec2::new(0.0, up),
                    ],
                );
                // the apron on the roof round the foot
                let m = s * 0.45;
                let apron = [
                    f0 + DVec2::new(-m, -m * 0.35),
                    f1 + DVec2::new(m, -m * 0.35),
                    f1 + dep + DVec2::new(m, 0.0) + BACK * m,
                    f0 + dep + DVec2::new(-m, 0.0) + BACK * m,
                ];
                polyline(&mut l, &[apron[3], apron[0], apron[1], apron[2]]);
                l(apron[0], f0);
                l(apron[1], f1);
            }
            RowKind::DormerAbutment => {
                // a cheek standing on the slope, the sheet turned up its
                // face and out over the roof
                let s = (w * 0.25).min(h * 0.4);
                let fall = DVec2::new(1.0, -0.45).normalize();
                let a = c + DVec2::new(-s * 1.6, s * 0.55);
                let b = a + fall * s * 3.4;
                l(a, b);
                let foot = a + fall * s * 1.4;
                let top = foot + DVec2::new(0.0, s * 1.4);
                let back = foot + DVec2::new(-s * 0.35, 0.0) + fall * (-s * 0.35 * 0.45);
                l(foot, top);
                l(back, back + DVec2::new(0.0, s * 1.4 + s * 0.16));
                l(top, back + DVec2::new(0.0, s * 1.4 + s * 0.16));
                // the flashing: up the face, onto the roof
                let up = foot + DVec2::new(s * 0.08, s * 0.45);
                let low = foot + DVec2::new(s * 0.08, 0.0) + fall * (s * 0.9);
                polyline(
                    &mut l,
                    &[
                        up,
                        foot + DVec2::new(s * 0.08, s * 0.05),
                        low + DVec2::new(0.0, s * 0.05),
                    ],
                );
            }
            RowKind::DormerValley | RowKind::DormerJunction => {
                // two slopes meeting, the sheet laid in the fold
                let s = (w * 0.3).min(h * 0.45);
                let deep = if kind == RowKind::DormerValley {
                    s * 0.55
                } else {
                    s * 0.2
                };
                let (a, m, b) = (
                    c + DVec2::new(-s * 1.5, s * 0.5),
                    c + DVec2::new(0.0, s * 0.5 - deep),
                    c + DVec2::new(s * 1.5, s * 0.5),
                );
                polyline(&mut l, &[a, m, b]);
                let lift = DVec2::new(0.0, s * 0.08);
                polyline(
                    &mut l,
                    &[a.lerp(m, 0.55) + lift, m + lift, m.lerp(b, 0.45) + lift],
                );
                l(a, a + BACK * s);
                l(m, m + BACK * s);
                l(b, b + BACK * s);
                polyline(&mut l, &[a + BACK * s, m + BACK * s, b + BACK * s]);
            }
            RowKind::Outlet => {
                // the outlet's bowl seen from above and in front
                let r = (w.min(h) * 0.25).min(5.0);
                for (k, dy) in [(1.0, 0.0), (0.55, -r * 0.15)] {
                    polyline(
                        &mut l,
                        &arc(
                            c + DVec2::new(0.0, dy),
                            DVec2::new(r * k, r * k * 0.45),
                            0.0,
                            2.0 * PI,
                            24,
                        ),
                    );
                }
                // its pipe going down
                let t = r * 0.45;
                l(c + DVec2::new(-t, -r * 0.2), c + DVec2::new(-t, -r * 1.6));
                l(c + DVec2::new(t, -r * 0.2), c + DVec2::new(t, -r * 1.6));
                polyline(
                    &mut l,
                    &arc(
                        c + DVec2::new(0.0, -r * 1.6),
                        DVec2::new(t, t * 0.45),
                        PI,
                        2.0 * PI,
                        12,
                    ),
                );
            }
        }
    }
    for (a, b) in hidden {
        line(items, id, Pen::Hidden, a, b);
    }
}

/// A small ring of segments round `c`.
fn items_ring(l: &mut impl FnMut(DVec2, DVec2), c: DVec2, r: f64) {
    polyline(l, &arc(c, DVec2::splat(r), 0.0, 2.0 * PI, 12));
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
                if r.developed_mm > 0.0 {
                    num(r.developed_mm)
                } else {
                    "-".into()
                },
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
        // clear of the title block, it stays where it is; grown down into
        // it, it is raised over it
        assert!(clear_of_title_block(doc.model()).is_none());
        let vp = doc
            .model()
            .iter()
            .find(|e| {
                matches!(&e.kind, ElementKind::Viewport(vp)
                if vp.sheet == sheet && doc.model().get(vp.view).is_some_and(is_table))
            })
            .unwrap()
            .clone();
        let ElementKind::Sheet(s) = doc.model().get(sheet).unwrap().kind.clone() else {
            unreachable!()
        };
        let block = crate::sheet::title_block_bounds(doc.model(), &s);
        let mut low = vp.clone();
        if let ElementKind::Viewport(v) = &mut low.kind {
            v.center = (block.0 + block.1) / 2.0;
        }
        doc.commit(Transaction::new("low").replace(vp.clone(), low.clone()))
            .unwrap();
        let tx = clear_of_title_block(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        assert!(clear_of_title_block(doc.model()).is_none());
        doc.commit(
            Transaction::new("back").replace(doc.model().get(vp.id).unwrap().clone(), vp.clone()),
        )
        .unwrap();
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
