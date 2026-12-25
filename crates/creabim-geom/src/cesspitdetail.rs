//! The drawing of a cesspit (George 2026-12-11: "budeme potrebovať aj
//! samostatný výkres do ZTI, kde bude už reálne okótovaná tá žumpa podľa
//! toho, aká bude"): its section A-A' and plan with every size of the
//! maker's type, as KLARTEC's drawings (L, Š, V, B, Vn, DN, Ø 600), the
//! walls and bottom, the inlet, the cover, and the levels where it is
//! placed; under them the maker's values and how it is laid.
//!
//! The drawing reads the placed cesspit (the view's
//! [`View::detail_of`](creabim_core::View::detail_of)) each time, so it
//! follows a change of its size, cover or height at once.

use crate::annotation::TextLook;
use crate::paper::Anchor;
use crate::plan::{Pen, PlanItem, PlanView};
use creabim_core::catalogue::cesspit::{self, Tank, FRAME, TWIN_PIPE};
use creabim_core::words::tr;
use creabim_core::{
    Element, ElementId, ElementKind, Hatch, LineLook, LinePen, LineType, Model, ScheduleCategory,
    Transaction, View,
};
use glam::DVec2;

/// Letter heights, paper mm: the title, the headings, the texts.
pub(crate) const TITLE: f64 = 5.0;
pub(crate) const HEAD: f64 = 3.5;
pub(crate) const TEXT: f64 = 2.5;

pub(crate) const fn pen(pen: LinePen, kind: LineType) -> Pen {
    Pen::Drafted(LineLook { pen, kind })
}
/// What is cut: the concrete's outline.
pub(crate) const CUT: Pen = pen(LinePen::VeryThick, LineType::Solid);
/// Pipes, the cover, the ground.
pub(crate) const EDGE: Pen = pen(LinePen::Thick, LineType::Solid);
pub(crate) const THIN: Pen = pen(LinePen::Thin, LineType::Solid);
/// What lies above the plan's cut: the opening, the cover.
pub(crate) const ABOVE: Pen = pen(LinePen::Thin, LineType::Dashed);
/// The sewer going on outside the drawing, the section line.
pub(crate) const AXIS: Pen = pen(LinePen::Thin, LineType::DashDot);

/// The scale of a new drawing: 1:25 as the maker's, 1:50 for the long
/// ones (over 4 m).
pub fn scale_for(t: &Tank) -> f64 {
    if t.l > 4.0 {
        50.0
    } else {
        25.0
    }
}

/// Is `v` a cesspit's drawing?
pub fn is_drawing(v: &View) -> bool {
    matches!(v.kind, creabim_core::ViewKind::Schedule { category, .. }
        if category == ScheduleCategory::CesspitDetail)
}

/// The placed cesspit `id`: its size, cover class and where its bottom
/// lies, m from ±0,000.
fn placed(model: &Model, id: ElementId) -> Option<(Tank, &'static str, f64)> {
    let e = model.get(id)?;
    let t = creabim_core::objects::type_of(model, e)?;
    let (tank, cover) = cesspit::of_key(t.catalogue.as_deref()?)?;
    let bottom = creabim_core::objects::base_z(model, e)?;
    Some((tank, cover, bottom))
}

/// The cesspits placed in the model.
pub fn cesspits(model: &Model) -> Vec<ElementId> {
    model
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Object(_)) && placed(model, e.id).is_some())
        .map(|e| e.id)
        .collect()
}

/// The drawings made of cesspit `id`.
pub fn views_of(model: &Model, id: ElementId) -> Vec<ElementId> {
    model
        .iter()
        .filter(
            |e| matches!(&e.kind, ElementKind::View(v) if is_drawing(v) && v.detail_of == Some(id)),
        )
        .map(|e| e.id)
        .collect()
}

/// A new drawing of cesspit `id` (none when it is no cesspit), its
/// title its own (the sheet's title for the view hidden).
pub fn new_view(model: &Model, id: ElementId) -> Option<Element> {
    let (t, _, _) = placed(model, id)?;
    let t = &t;
    let mut v = View::schedule(ScheduleCategory::CesspitDetail);
    v.scale = scale_for(t);
    v.detail_of = Some(id);
    v.sheet_title.hidden = true;
    Some(Element::new(
        format!("{} – {}", tr("Cesspit"), t.code),
        ElementKind::View(v),
    ))
}

/// The view's scale follows the size: a bigger or smaller type chosen
/// later keeps its drawing readable. The change, when there is one.
pub fn keep_scale(model: &Model) -> Option<Transaction> {
    let mut tx = Transaction::new("Cesspit drawing scale");
    for e in model.iter() {
        let ElementKind::View(v) = &e.kind else {
            continue;
        };
        if !is_drawing(v) {
            continue;
        }
        let Some((t, _, _)) = v.detail_of.and_then(|id| placed(model, id)) else {
            continue;
        };
        let t = &t;
        let want = scale_for(t);
        if (v.scale - want).abs() > 1e-9 {
            let mut after = e.clone();
            if let ElementKind::View(w) = &mut after.kind {
                w.scale = want;
            }
            tx = tx.replace(e.clone(), after);
        }
    }
    (!tx.ops.is_empty()).then_some(tx)
}

/// The cesspits placed, as a table (for the exports): type, volume,
/// sizes, inlet, cover.
pub fn schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row, Schedule};
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let rows: Vec<Row> = cesspits(model)
        .into_iter()
        .filter_map(|id| {
            let (t, cover, bottom) = placed(model, id)?;
            let t = &t;
            Some(Row {
                id,
                cells: vec![
                    t.code.to_string(),
                    t.volume_text(),
                    t.size_text(),
                    mm(t.b),
                    mm(t.vn),
                    format!("DN {}", t.dn),
                    cover.to_string(),
                    level_text(bottom),
                ],
                group: false,
            })
        })
        .collect();
    Schedule {
        category: ScheduleCategory::CesspitDetail,
        columns: vec![
            col("Type", 24.0, false),
            col("Volume", 14.0, true),
            col("Size", 36.0, false),
            col("B", 12.0, true),
            col("Vn", 12.0, true),
            col("Inlet DN", 16.0, false),
            col("Cover Ø 600", 16.0, false),
            col("Bottom level", 18.0, false),
        ],
        listed: rows.len(),
        rows,
        totals: vec![],
        above_totals: vec![],
    }
}

pub(crate) struct Pen2<'a> {
    pub(crate) items: &'a mut Vec<PlanItem>,
    pub(crate) id: ElementId,
}

impl Pen2<'_> {
    pub(crate) fn line(&mut self, a: DVec2, b: DVec2, pen: Pen) {
        self.items.push(PlanItem::Line {
            id: self.id,
            pen,
            a,
            b,
        });
    }

    pub(crate) fn lines(&mut self, pts: &[DVec2], pen: Pen) {
        for w in pts.windows(2) {
            self.line(w[0], w[1], pen);
        }
    }

    pub(crate) fn fill(&mut self, points: Vec<DVec2>, hatch: Hatch, rgb: Option<[f32; 3]>) {
        self.items.push(PlanItem::Fill {
            id: self.id,
            points,
            hatch,
            rgb,
        });
    }

    pub(crate) fn rect(&mut self, lo: DVec2, hi: DVec2, pen: Pen) {
        let c = [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y), lo];
        self.lines(&c, pen);
    }

    pub(crate) fn circle(&mut self, c: DVec2, r: f64, pen: Pen) {
        self.items.push(PlanItem::Arc {
            id: self.id,
            pen,
            center: c,
            radius: r,
            start: 0.0,
            end: std::f64::consts::TAU,
        });
    }

    pub(crate) fn text(&mut self, at: DVec2, text: &str, size: f64, align: Anchor) {
        self.items.push(PlanItem::Text {
            id: self.id,
            at,
            text: text.to_string(),
            size,
            align,
            mm: 1.0,
            rgb: None,
            bold: false,
        });
    }

    /// A dimension from `a` to `b` with its text, its line `offset` to
    /// their left.
    pub(crate) fn dim(&mut self, a: DVec2, b: DVec2, offset: f64, text: String) {
        self.items.push(PlanItem::Dimension {
            id: self.id,
            a,
            b,
            offset,
            text,
            look: TextLook {
                size: 2.0,
                end_size: 1.6,
                ..TextLook::default()
            },
            witness: None,
            breaks: vec![],
            below: None,
            place: Default::default(),
        });
    }

    /// A chain of dimensions through `pts`, each with its own text. A
    /// text longer than its stretch goes out along the line on a leader:
    /// the first one's before the chain, the others' past its end, one
    /// after another.
    pub(crate) fn chain(&mut self, pts: &[(DVec2, String)], offset: f64) {
        let n = pts.len().saturating_sub(1);
        let mut carry = 0.0;
        for (i, w) in pts.windows(2).enumerate() {
            let (a, b) = (w[0].0, w[1].0);
            let text = w[1].1.clone();
            let len = a.distance(b);
            let wide = text.chars().count() as f64 * 2.0 * 0.5 + 0.5;
            // once one went out past the end, the rest follow it out
            if (len >= wide && carry == 0.0) || len < 1e-9 || n == 1 {
                self.dim(a, b, offset, text);
                continue;
            }
            let dir = (b - a) / len;
            let shift = if i == 0 {
                -dir * (len / 2.0 + wide / 2.0 + 1.0)
            } else {
                let s = dir * (len / 2.0 + wide / 2.0 + 1.0 + carry);
                carry += wide + 1.0;
                s
            };
            self.dim_placed(a, b, offset, text, shift);
        }
    }

    /// [`Pen2::dim`] with its text moved by `shift` on a leader.
    pub(crate) fn dim_placed(
        &mut self,
        a: DVec2,
        b: DVec2,
        offset: f64,
        text: String,
        shift: DVec2,
    ) {
        self.items.push(PlanItem::Dimension {
            id: self.id,
            a,
            b,
            offset,
            text,
            look: TextLook {
                size: 2.0,
                end_size: 1.6,
                ..TextLook::default()
            },
            witness: None,
            breaks: vec![],
            below: None,
            place: crate::plan::DimPlace {
                shift,
                manual: true,
                leader: true,
                ..Default::default()
            },
        });
    }

    /// A height mark at `at`: its triangle on the line, the line out to
    /// `len` (left when negative) and the height over it.
    pub(crate) fn level(&mut self, at: DVec2, len: f64, z: f64) {
        let end = at + DVec2::new(len, 0.0);
        self.line(at, end, THIN);
        let tip = at + DVec2::new(len.signum() * 4.0, 0.0);
        self.lines(
            &[
                tip,
                tip + DVec2::new(-1.3, 2.0),
                tip + DVec2::new(1.3, 2.0),
                tip,
            ],
            THIN,
        );
        let x = if len < 0.0 { end.x } else { tip.x - 1.3 };
        self.text(
            DVec2::new(x, at.y + 3.6),
            &level_text(z),
            TEXT,
            Anchor::Start,
        );
    }
}

/// The outline of cut pieces of one material drawn as one body (George
/// 2026-12-15: "pri žumpe sú nejaké chybné hrúbky čiar"; the project's
/// rule: one material, one surface, no seam): every edge of every piece
/// with `pen`, less where it lies on another piece's edge, the joint
/// between two pieces of one cast.
pub(crate) fn merged_outline(p: &mut Pen2, pieces: &[Vec<DVec2>], pen: Pen) {
    const EPS: f64 = 1e-6;
    let edges = |poly: &Vec<DVec2>| -> Vec<(DVec2, DVec2)> {
        (0..poly.len())
            .map(|i| (poly[i], poly[(i + 1) % poly.len()]))
            .filter(|(a, b)| a.distance(*b) > EPS)
            .collect()
    };
    for (i, poly) in pieces.iter().enumerate() {
        for (a, b) in edges(poly) {
            let len = a.distance(b);
            let dir = (b - a) / len;
            // the stretches of this edge another piece's edge lies on
            let mut covered: Vec<(f64, f64)> = vec![];
            for (j, other) in pieces.iter().enumerate() {
                if j == i {
                    continue;
                }
                for (c, d) in edges(other) {
                    let off = |q: DVec2| (q - a).perp_dot(dir).abs();
                    if off(c) > 1e-4 || off(d) > 1e-4 {
                        continue;
                    }
                    let (t0, t1) = ((c - a).dot(dir), (d - a).dot(dir));
                    let (t0, t1) = (t0.min(t1).max(0.0), t0.max(t1).min(len));
                    if t1 - t0 > EPS {
                        covered.push((t0, t1));
                    }
                }
            }
            covered.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut t = 0.0;
            for (t0, t1) in covered {
                if t0 > t + EPS {
                    p.line(a + dir * t, a + dir * t0, pen);
                }
                t = f64::max(t, t1);
            }
            if len > t + EPS {
                p.line(a + dir * t, b, pen);
            }
        }
    }
}

/// A height as the drawings write it: "+0,150", "-2,070", "±0,000".
pub(crate) fn level_text(z: f64) -> String {
    let s = format!("{:.3}", z.abs()).replace('.', ",");
    if z.abs() < 5e-4 {
        format!("±{s}")
    } else if z < 0.0 {
        format!("-{s}")
    } else {
        format!("+{s}")
    }
}

/// Metres as whole millimetres.
pub(crate) fn mm(m: f64) -> String {
    format!("{}", (m * 1000.0).round())
}

/// The drawing of view `view` in paper millimetres, its top left corner
/// at the origin.
pub fn drawing(view: ElementId, model: &Model) -> PlanView {
    let mut items = vec![];
    let mut p = Pen2 {
        items: &mut items,
        id: view,
    };
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return PlanView { items };
    };
    let Some((t, cover, bottom)) = v.detail_of.and_then(|id| placed(model, id)) else {
        let name = model.get(view).map_or(String::new(), |e| e.name.clone());
        p.text(DVec2::ZERO, &name, TITLE, Anchor::Start);
        p.text(
            DVec2::new(0.0, -7.0),
            &tr("The cesspit of this drawing is no longer in the model."),
            TEXT,
            Anchor::Start,
        );
        return PlanView { items };
    };
    let t = &t;
    let k = 1000.0 / v.scale.max(1.0);
    // the title, as the maker names it
    p.text(
        DVec2::ZERO,
        &tr(&cesspit::legend(t, false)),
        TITLE,
        Anchor::Start,
    );
    p.text(
        DVec2::new(0.0, -6.0),
        &tr("Watertight accumulation tank (cesspit) KLARTEC, precast reinforced concrete C 30/37 or C 35/45 (STN EN 206-1), technical approval TO-10/0044"),
        TEXT,
        Anchor::Start,
    );
    let scale = format!("M 1:{}", v.scale.round());
    let top = -36.0;
    let sec_right = section(&mut p, t, cover, bottom, k, top);
    p.text(
        DVec2::new(0.0, top + 20.0),
        &format!("{} A-A´", tr("SECTION")),
        HEAD,
        Anchor::Start,
    );
    p.text(DVec2::new(34.0, top + 20.0), &scale, TEXT, Anchor::Start);
    // the plan right of the section, its top level with the ground
    let px = sec_right + 20.0;
    p.text(DVec2::new(px, top + 20.0), &tr("PLAN"), HEAD, Anchor::Start);
    p.text(
        DVec2::new(px + 34.0, top + 20.0),
        &scale,
        TEXT,
        Anchor::Start,
    );
    let plan_bottom = plan(&mut p, t, k, DVec2::new(px, top - 4.0));
    let sec_bottom = top - (t.height() + FRAME.1) * k - 26.0;
    // the maker's values and how it is laid, under both
    let y = sec_bottom.min(plan_bottom) - 8.0;
    table(&mut p, t, cover, y);
    PlanView { items }
}

/// The section A-A´ along the tank through its (first) inlet and
/// opening, the ground at `top`: the concrete cut, the cover, the inlet,
/// the dimensions and the levels. The right edge it takes, mm.
fn section(p: &mut Pen2, t: &Tank, cover: &str, bottom: f64, k: f64, top: f64) -> f64 {
    let h = t.height();
    let zs = h - t.b;
    let ground = h + FRAME.1;
    let (x0, x1) = (-t.l / 2.0, t.l / 2.0);
    let od = t.pipe_od();
    let r = od / 2.0;
    let za = t.inlet_axis();
    let wall = t.wall.0.max(t.wall.1);
    // the left room: the sewer coming in, the dimensions of Vn
    let left = 14.0 + 0.6 * k;
    let at = |x: f64, z: f64| DVec2::new(left + (x - x0) * k, top - (ground - z) * k);
    // the holes in each tank's walls: the inlet, KL AN 24's joining pipe
    let spans = t.spans();
    let (dj, zj) = TWIN_PIPE;
    let holes = |i: usize, right: bool| -> Vec<(f64, f64)> {
        let mut v = vec![];
        if i == 0 && !right {
            v.push((za - r - 0.015, za + r + 0.015));
        }
        if t.twin && ((i == 0 && right) || (i == 1 && !right)) {
            v.push((zj - dj / 2.0, zj + dj / 2.0));
        }
        v
    };
    for (i, &(a, b)) in spans.iter().enumerate() {
        // the tank's concrete cut: the bottom, the walls broken where
        // pipes pass, the roof slab either side of its opening Ø 600; one
        // cast, so one outline without joints
        let mut cast: Vec<Vec<DVec2>> = vec![];
        cast.push(vec![at(a, 0.0), at(b, 0.0), at(b, t.floor), at(a, t.floor)]);
        for right in [false, true] {
            let mut zs_list = vec![t.floor];
            for (lo, hi) in holes(i, right) {
                zs_list.push(lo);
                zs_list.push(hi);
            }
            zs_list.push(zs);
            for piece in zs_list.chunks(2) {
                let (z0, z1) = (piece[0], piece[1]);
                let (w0, w1) = (t.wall_at(z0), t.wall_at(z1));
                cast.push(if right {
                    vec![at(b, z0), at(b, z1), at(b - w1, z1), at(b - w0, z0)]
                } else {
                    vec![at(a, z0), at(a, z1), at(a + w1, z1), at(a + w0, z0)]
                });
            }
        }
        let oc = t.openings()[i].x;
        for (s0, s1) in [(a, oc - 0.3), (oc + 0.3, b)] {
            cast.push(vec![at(s0, zs), at(s1, zs), at(s1, h), at(s0, h)]);
        }
        for piece in &cast {
            p.fill(piece.clone(), Hatch::Reinforced, None);
        }
        merged_outline(p, &cast, CUT);
        // the cover in its frame, on the slab, its top the ground
        let iron = Some([0.25, 0.25, 0.26]);
        for s in [-1.0, 1.0] {
            let flange = [
                at(oc + s * 0.3, h),
                at(oc + s * FRAME.0 / 2.0, h),
                at(oc + s * FRAME.0 / 2.0, h + 0.02),
                at(oc + s * 0.345, h + 0.02),
                at(oc + s * 0.345, ground),
                at(oc + s * 0.3, ground),
            ];
            p.fill(flange.to_vec(), Hatch::Solid, iron);
            let mut ring = flange.to_vec();
            ring.push(flange[0]);
            p.lines(&ring, EDGE);
        }
        p.rect(at(oc - 0.3, ground - 0.04), at(oc + 0.3, ground), EDGE);
        // the ground beside it
        let (g0, g1) = if i == 0 {
            (x0 - 0.6, oc - 0.345)
        } else {
            (spans[i - 1].1, oc - 0.345)
        };
        p.line(at(g0, ground), at(g1, ground), EDGE);
        let end = if i + 1 < spans.len() {
            spans[i + 1].0
        } else {
            x1 + 0.6
        };
        p.line(at(oc + 0.345, ground), at(end, ground), EDGE);
        // the opening's place and size above the ground
        let up = 6.0;
        p.chain(
            &[
                (at(a, ground), String::new()),
                (at(oc - 0.3, ground), mm(oc - 0.3 - a)),
                (at(oc + 0.3, ground), "Ø 600".into()),
                (at(b, ground), mm(b - oc - 0.3)),
            ],
            up,
        );
    }
    // the ground's hatch strip beside the tank
    for (g0, g1) in [(x0 - 0.6, x0), (x1, x1 + 0.6)] {
        p.fill(
            vec![
                at(g0, ground),
                at(g1, ground),
                at(g1, ground) - DVec2::new(0.0, 2.5),
                at(g0, ground) - DVec2::new(0.0, 2.5),
            ],
            Hatch::Ground,
            None,
        );
    }
    // the inlet: its sleeve in the wall, the pipe 150 out (where the
    // sewer joins) and on, the elbow down inside
    let out = x0 - 0.15;
    let inside = x0 + wall + 0.15;
    p.rect(at(x0, za - r - 0.015), at(x0 + wall, za + r + 0.015), THIN);
    p.line(at(out, za + r), at(inside, za + r), EDGE);
    p.line(at(out, za - r), at(inside, za - r), EDGE);
    p.line(at(out, za - r), at(out, za + r), EDGE);
    if let Some(d) = t.dip {
        let xe = inside - 2.0 * r;
        p.line(at(inside, za + r), at(inside, za - d), EDGE);
        p.line(at(xe, za - r), at(xe, za - d), EDGE);
        p.line(at(xe, za - d), at(inside, za - d), EDGE);
    } else {
        p.line(at(inside, za - r), at(inside, za + r), EDGE);
    }
    // the sewer on outside, its axis
    p.line(at(x0 - 0.6, za), at(out, za), AXIS);
    // its words over the ground at the drawing's left edge, a leader
    // down to the pipe's end
    let g = at(x0, ground).y;
    p.text(
        DVec2::new(0.0, g + 8.5),
        &format!("{} DN {}", tr("Inlet"), t.dn),
        TEXT,
        Anchor::Start,
    );
    p.text(
        DVec2::new(0.0, g + 4.5),
        &format!("KG DN {}", t.kg),
        TEXT,
        Anchor::Start,
    );
    p.line(DVec2::new(0.0, g + 3.6), DVec2::new(12.0, g + 3.6), THIN);
    p.line(DVec2::new(12.0, g + 3.6), at(out, za + r), THIN);
    // KL AN 24: the pipe from the first tank into the second
    if t.twin {
        let (a, b) = (spans[0].1 - t.wall.0, spans[1].0 + t.wall.0);
        p.rect(at(a, zj - dj / 2.0), at(b, zj + dj / 2.0), EDGE);
    }
    // the lengths under it: the walls and inside, and L
    p.chain(&along(t, t.wall_at(t.floor), |x| at(x, 0.0)), -6.0);
    let length = if t.round { "D" } else { "L" };
    p.dim(
        at(x0, 0.0),
        at(x1, 0.0),
        -13.0,
        format!("{length} = {}", mm(t.l)),
    );
    // the heights on the right: bottom, inside, slab, frame; V (under
    // the slab, or KL AN 20 and 33 over all); to the ground
    p.chain(
        &[
            (at(x1, 0.0), String::new()),
            (at(x1, t.floor), mm(t.floor)),
            (at(x1, zs), mm(zs - t.floor)),
            (at(x1, h), format!("B = {}", mm(t.b))),
            (at(x1, ground), mm(FRAME.1)),
        ],
        -6.0,
    );
    let v_top = if t.v_whole { h } else { zs };
    p.dim(
        at(x1, 0.0),
        at(x1, v_top),
        -14.0,
        format!("V = {}", mm(t.v)),
    );
    p.dim(at(x1, 0.0), at(x1, ground), -22.0, mm(ground));
    // the inlet's height on the left: Vn to the pipe's bottom
    p.dim(
        at(x0, 0.0),
        at(x0, t.vn),
        8.0 + 0.6 * k,
        format!("Vn = {}", mm(t.vn)),
    );
    // the levels from ±0,000 where it is placed: ground (the cover's
    // top), the inlet's bottom, the tank's bottom
    let right = at(x1, 0.0).x + 40.0;
    for z in [ground, 0.0] {
        let y = at(x1, z).y;
        p.level(DVec2::new(right, y), -12.0, bottom + z);
        p.line(
            DVec2::new(at(x1, 0.0).x, y),
            DVec2::new(right - 12.0, y),
            THIN,
        );
    }
    p.level(
        at(x0 - 0.6, za - r) - DVec2::new(2.0, 0.0),
        -10.0,
        bottom + za - r,
    );
    let _ = cover;
    right + 4.0
}

/// The chain along the tank: each wall `wall` thick and the inside; or
/// KL AN 24's two tanks and the gap between them.
fn along(t: &Tank, wall: f64, at: impl Fn(f64) -> DVec2) -> Vec<(DVec2, String)> {
    let spans = t.spans();
    let mut row = vec![(at(spans[0].0), String::new())];
    if t.twin {
        let mut last = spans[0].0;
        for &(a, b) in &spans {
            if a > last + 1e-9 {
                row.push((at(a), mm(a - last)));
            }
            row.push((at(b), mm(b - a)));
            last = b;
        }
        return row;
    }
    let (a, b) = spans[0];
    row.push((at(a + wall), mm(wall)));
    row.push((at(b - wall), mm(b - a - 2.0 * wall)));
    row.push((at(b), mm(wall)));
    row
}

/// The plan, its top left corner at `o`: the walls cut at the inlet's
/// height, the inlet, the opening and cover above dashed, the section
/// line A-A´, the dimensions. Its lowest y, mm.
fn plan(p: &mut Pen2, t: &Tank, k: f64, o: DVec2) -> f64 {
    let (x0, x1, w) = (-t.l / 2.0, t.l / 2.0, t.w);
    let left = 0.3 * k + 14.0;
    let at = |x: f64, y: f64| DVec2::new(o.x + left + (x - x0) * k, o.y + y * k);
    let za = t.inlet_axis();
    let r = t.pipe_od() / 2.0;
    let wa = t.wall_at(za);
    let ys = t.inlet_ys();
    let spans = t.spans();
    if t.round {
        let c = at(0.0, -w / 2.0);
        let (ro, ri) = (t.l / 2.0 * k, (t.l / 2.0 - wa) * k);
        let n = 48;
        for i in 0..n {
            let a0 = std::f64::consts::TAU * i as f64 / n as f64;
            let a1 = std::f64::consts::TAU * (i + 1) as f64 / n as f64;
            let q = |r: f64, a: f64| c + DVec2::from_angle(a) * r;
            p.fill(
                vec![q(ri, a0), q(ro, a0), q(ro, a1), q(ri, a1)],
                Hatch::Reinforced,
                None,
            );
        }
        p.circle(c, ro, CUT);
        p.circle(c, ri, CUT);
    } else {
        for &(a, b) in &spans {
            // the walls, the inlet wall broken where the pipes pass
            let mut cuts: Vec<f64> = vec![-w];
            if (a - x0).abs() < 1e-9 {
                for &y in ys.iter().rev() {
                    cuts.push(y - r - 0.015);
                    cuts.push(y + r + 0.015);
                }
            }
            cuts.push(0.0);
            // the walls cut, one cast: one outline without joints
            let mut cast: Vec<Vec<DVec2>> = vec![];
            for piece in cuts.chunks(2) {
                let (y0, y1) = (piece[0], piece[1]);
                cast.push(vec![at(a, y0), at(a + wa, y0), at(a + wa, y1), at(a, y1)]);
            }
            cast.push(vec![at(b - wa, -w), at(b, -w), at(b, 0.0), at(b - wa, 0.0)]);
            for (y, s) in [(-w, 1.0), (0.0, -1.0)] {
                cast.push(vec![
                    at(a + wa, y),
                    at(b - wa, y),
                    at(b - wa, y + s * wa),
                    at(a + wa, y + s * wa),
                ]);
            }
            for piece in &cast {
                p.fill(piece.clone(), Hatch::Reinforced, None);
            }
            merged_outline(p, &cast, CUT);
        }
    }
    // the opening Ø 600 and the cover's frame above the cut, dashed
    for c in t.openings() {
        let c = at(c.x, c.y);
        p.circle(c, 0.3 * k, ABOVE);
        p.circle(c, FRAME.0 / 2.0 * k, ABOVE);
    }
    // the inlets: the pipe through the wall, 150 out and the elbow down
    let wall = t.wall.0.max(t.wall.1);
    let (out, inside) = (x0 - 0.15, x0 + wall + 0.15);
    for &y in &ys {
        p.line(at(out, y + r), at(inside, y + r), EDGE);
        p.line(at(out, y - r), at(inside, y - r), EDGE);
        p.line(at(out, y - r), at(out, y + r), EDGE);
        if t.dip.is_some() {
            p.circle(at(inside - r, y), r * k, EDGE);
        } else {
            p.line(at(inside, y - r), at(inside, y + r), EDGE);
        }
        p.line(at(x0 - 0.3, y), at(out, y), AXIS);
    }
    if t.twin {
        let (dj, _) = TWIN_PIPE;
        let (a, b) = (spans[0].1 - t.wall.0, spans[1].0 + t.wall.0);
        p.rect(at(a, -w / 2.0 - dj / 2.0), at(b, -w / 2.0 + dj / 2.0), EDGE);
    }
    // the section line A-A´ through the first inlet, its ends past the
    // outline, the letters by them
    let y = ys[0];
    let (ea, eb) = (
        at(x0 - 0.3, y) - DVec2::new(6.0, 0.0),
        at(x1, y) + DVec2::new(7.0, 0.0),
    );
    p.line(ea, ea + DVec2::new(6.0, 0.0), CUT);
    p.line(eb - DVec2::new(6.0, 0.0), eb, CUT);
    p.line(ea + DVec2::new(6.0, 0.0), eb - DVec2::new(6.0, 0.0), AXIS);
    p.text(ea + DVec2::new(1.0, 3.0), "A", HEAD, Anchor::Start);
    p.text(eb + DVec2::new(-1.0, 3.0), "A´", HEAD, Anchor::End);
    // the dimensions: the walls and L under it, Š on the right, the
    // inlets on the left, the openings over it
    if t.round {
        // a round one's diameter across it, slanting
        let c = DVec2::new(0.0, -w / 2.0);
        let d = DVec2::from_angle(std::f64::consts::FRAC_PI_4) * t.l / 2.0;
        let (a, b) = (c - d, c + d);
        p.dim(at(a.x, a.y), at(b.x, b.y), 0.0, format!("D = {}", mm(t.l)));
    } else {
        p.chain(&along(t, wa, |x| at(x, -w)), -6.0);
        p.dim(at(x0, -w), at(x1, -w), -13.0, format!("L = {}", mm(t.l)));
    }
    if !t.round {
        p.chain(
            &[
                (at(x1, -w), String::new()),
                (at(x1, -w + wa), mm(wa)),
                (at(x1, -wa), mm(w - 2.0 * wa)),
                (at(x1, 0.0), mm(wa)),
            ],
            -10.0,
        );
        p.dim(at(x1, -w), at(x1, 0.0), -17.0, format!("Š = {}", mm(w)));
    }
    let mut side = vec![(at(x0, -w), String::new())];
    let mut last = -w;
    for &y in ys.iter().rev() {
        side.push((at(x0, y), mm(y - last)));
        last = y;
    }
    side.push((at(x0, 0.0), mm(-last)));
    p.chain(&side, 8.0 + 0.3 * k);
    if !t.round {
        let mut over = vec![(at(x0, 0.0), String::new())];
        let mut last = x0;
        for c in t.openings() {
            over.push((at(c.x, 0.0), mm(c.x - last)));
            last = c.x;
        }
        over.push((at(x1, 0.0), mm(x1 - last)));
        p.chain(&over, 6.0);
    }
    at(x0, -w).y - 20.0
}

/// The maker's values and how it is laid, from `y` down.
fn table(p: &mut Pen2, t: &Tank, cover: &str, y: f64) {
    let mut rows: Vec<(String, String)> = vec![
        (tr("Type"), t.code.to_string()),
        (tr("Volume"), format!("{} m³", t.volume_text())),
        (tr("Inlet DN"), format!("{} mm (KG DN {})", t.dn, t.kg)),
    ];
    if t.round {
        rows.push((tr("Outer diameter D"), mm(t.l)));
    } else {
        rows.push((tr("Outer length L"), mm(t.l)));
        rows.push((tr("Outer width Š"), mm(t.w)));
    }
    rows.push((tr("Height V"), mm(t.v)));
    rows.push((tr("Roof slab thickness B"), mm(t.b)));
    rows.push((tr("Inlet pipe above the bottom Vn"), mm(t.vn)));
    rows.push((tr("Height over all"), mm(t.height())));
    rows.push((
        tr("Walls / bottom (off the maker's drawing)"),
        if t.wall.0 == t.wall.1 {
            format!("{} / {}", mm(t.wall.0), mm(t.floor))
        } else {
            format!("{}–{} / {}", mm(t.wall.0), mm(t.wall.1), mm(t.floor))
        },
    ));
    rows.push((
        tr("Cover Ø 600"),
        tr(&format!("Cast-iron cover Ø 600, class {cover}")),
    ));
    let mut y = y;
    p.text(
        DVec2::new(0.0, y),
        &tr("Maker's values"),
        HEAD,
        Anchor::Start,
    );
    y -= 6.0;
    for (k, v) in rows {
        p.text(DVec2::new(0.0, y), &k, TEXT, Anchor::Start);
        p.text(DVec2::new(70.0, y), &v, TEXT, Anchor::Start);
        y -= 4.0;
    }
    y -= 3.0;
    p.text(
        DVec2::new(0.0, y),
        &tr("Laying the cesspit"),
        HEAD,
        Anchor::Start,
    );
    y -= 6.0;
    for note in [
        "laid by a crane on a level concrete base at least 200 larger on every side, on a 30 to 50 sand bed",
        "the pit's side at least 600 off the tank, reach for the emptying tanker",
        "a deeper one gets an access shaft of sewer rings",
        "Source: klartec.sk, Products › Accumulation tanks, its table and each type's drawing (2026-12-11).",
    ] {
        p.text(
            DVec2::new(0.0, y),
            &format!("– {}", tr(note)),
            TEXT,
            Anchor::Start,
        );
        y -= 4.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::catalogue::cesspit::{cesspit, TANKS};

    #[test]
    fn pieces_of_one_cast_have_no_joint_drawn() {
        // a bottom 4 × 1 and a wall 1 × 3 standing on its left end
        let bottom = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 1.0),
            DVec2::new(0.0, 1.0),
        ];
        let wall = vec![
            DVec2::new(0.0, 1.0),
            DVec2::new(1.0, 1.0),
            DVec2::new(1.0, 4.0),
            DVec2::new(0.0, 4.0),
        ];
        let mut items = vec![];
        let mut p = Pen2 {
            items: &mut items,
            id: ElementId::new(),
        };
        merged_outline(&mut p, &[bottom, wall], CUT);
        let lines: Vec<(DVec2, DVec2)> = items
            .iter()
            .filter_map(|i| match i {
                crate::plan::PlanItem::Line { a, b, pen, .. } => {
                    assert_eq!(*pen, CUT);
                    Some((*a, *b))
                }
                _ => None,
            })
            .collect();
        let total: f64 = lines.iter().map(|(a, b)| a.distance(*b)).sum();
        // the L's outline: 4 + 1 + 3 + 3 + 1 + 4, the joint left out
        assert!((total - 16.0).abs() < 1e-9, "{lines:?}");
        let on_joint = |q: DVec2| (q.y - 1.0).abs() < 1e-9 && q.x < 1.0 - 1e-9;
        assert!(!lines.iter().any(|(a, b)| on_joint((*a + *b) / 2.0)));
    }

    fn texts(d: &PlanView) -> Vec<String> {
        d.items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } | PlanItem::Dimension { text, .. } => {
                    Some(text.clone())
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn every_size_is_drawn_with_the_makers_dimensions() {
        for t in &TANKS {
            let mut doc = creabim_core::Document::from_model(creabim_core::sample::sample_house());
            let level = doc.model().levels().next().unwrap().0.id;
            let c = cesspit(t, "B 125");
            let (tx, id) =
                creabim_core::objects::place(doc.model(), &c, level, DVec2::new(-10.0, -5.0), 0.0);
            doc.commit(tx).unwrap();
            let view = new_view(doc.model(), id).unwrap();
            let vid = view.id;
            doc.commit(Transaction::new("v").insert(view)).unwrap();
            let d = drawing(vid, doc.model());
            let all = texts(&d);
            let has = |s: &str| all.iter().any(|x| x == s);
            let length = if t.round { "D" } else { "L" };
            assert!(
                has(&format!("{length} = {}", mm(t.l))),
                "{} {all:?}",
                t.code
            );
            if !t.round {
                assert!(has(&format!("Š = {}", mm(t.w))), "{}", t.code);
            }
            assert!(has(&format!("V = {}", mm(t.v))), "{}", t.code);
            assert!(has(&format!("B = {}", mm(t.b))), "{}", t.code);
            assert!(has(&format!("Vn = {}", mm(t.vn))), "{}", t.code);
            assert!(has("Ø 600"), "{}", t.code);
            assert!(
                all.iter().any(|x| x.contains(&format!("DN {}", t.dn))),
                "{}",
                t.code
            );
            // the cover lies on ±0,000 (the level it was placed on)
            assert!(has("±0,000"), "{} {all:?}", t.code);
            // a dimension chain adds up to its whole
            let (lo, hi) = d.bounds().unwrap();
            assert!(hi.y <= 6.0 && lo.x >= -1.0, "{}: {lo} {hi}", t.code);
        }
    }

    #[test]
    fn an_inlet_of_another_dn_is_drawn_as_ordered() {
        // George 2026-12-11: KL AN 20 fed by a KG 160
        let mut doc = creabim_core::Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let t = cesspit::by_code("KL AN 20").unwrap().with_dn(150);
        let c = cesspit(&t, "B 125");
        let (tx, id) =
            creabim_core::objects::place(doc.model(), &c, level, DVec2::new(-10.0, -5.0), 0.0);
        doc.commit(tx).unwrap();
        let view = new_view(doc.model(), id).unwrap();
        let vid = view.id;
        doc.commit(Transaction::new("v").insert(view)).unwrap();
        let all = texts(&drawing(vid, doc.model()));
        assert!(all.iter().any(|x| x.contains("DN 150")), "{all:?}");
        assert!(!all.iter().any(|x| x.contains("DN 315")), "{all:?}");
        assert!(
            all.iter()
                .any(|x| x.contains("KL AN 20, 20 m³, inlet DN 150")),
            "{all:?}"
        );
    }

    #[test]
    fn its_sheet_is_made_once_on_paper_it_fits() {
        let mut doc = creabim_core::Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let t = cesspit::by_code("KL AN 6").unwrap();
        let (tx, id) = creabim_core::objects::place(
            doc.model(),
            &cesspit(t, "B 125"),
            level,
            DVec2::new(-10.0, -5.0),
            0.0,
        );
        doc.commit(tx).unwrap();
        let (tx, sheet) = crate::docset::cesspit_sheet(doc.model(), id).unwrap();
        doc.commit(tx.unwrap()).unwrap();
        let Some(ElementKind::Sheet(s)) = doc.model().get(sheet).map(|e| &e.kind) else {
            panic!()
        };
        assert!(s.number.ends_with("_ZUM"), "{}", s.number);
        assert!(s.width <= 420.0 + 1e-9, "{} × {}", s.width, s.height);
        // asked again: the same sheet, nothing to change
        let (tx, again) = crate::docset::cesspit_sheet(doc.model(), id).unwrap();
        assert_eq!(again, sheet);
        assert!(tx.is_none());
        assert_eq!(views_of(doc.model(), id).len(), 1);
    }

    #[test]
    fn its_drawing_follows_a_new_size() {
        let mut doc = creabim_core::Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let small = cesspit::by_code("KL AN 6").unwrap();
        let (tx, id) = creabim_core::objects::place(
            doc.model(),
            &cesspit(small, "B 125"),
            level,
            DVec2::new(-10.0, -5.0),
            0.0,
        );
        doc.commit(tx).unwrap();
        let view = new_view(doc.model(), id).unwrap();
        let vid = view.id;
        doc.commit(Transaction::new("v").insert(view)).unwrap();
        assert_eq!(views_of(doc.model(), id), vec![vid]);
        // KL AN 24 instead: its type swapped as the Properties do
        let big = cesspit::by_code("KL AN 24").unwrap();
        let (tx, ty) = creabim_core::objects::add_to_model(doc.model(), &cesspit(big, "D 400"));
        doc.commit(tx).unwrap();
        let e = doc.model().get(id).unwrap().clone();
        let mut after = e.clone();
        after.of_type = Some(creabim_core::TypeRef::new(ty));
        doc.commit(Transaction::new("size").replace(e, after))
            .unwrap();
        let all = texts(&drawing(vid, doc.model()));
        assert!(all.iter().any(|x| x == "L = 7800"), "{all:?}");
        assert!(all.iter().any(|x| x.contains("D 400")), "{all:?}");
        // and its scale with it
        let tx = keep_scale(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        let Some(ElementKind::View(v)) = doc.model().get(vid).map(|e| &e.kind) else {
            panic!()
        };
        assert_eq!(v.scale, 50.0);
    }
}
