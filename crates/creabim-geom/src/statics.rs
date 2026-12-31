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

/// The soil the footings were checked with, for the summary report (B,
/// 7) Základy): none while no soil is given in the statics' settings.
pub fn soil_text(model: &Model) -> Option<String> {
    let s = settings(model);
    if s.soil.class.trim().is_empty() && s.ground_rd.is_none_or(|r| r <= 0.0) {
        return None;
    }
    let t = tables(model);
    let td = statics::take_down(model, &s, &t);
    let c = creabim_services::foundation::check(model, &td, &t, &s);
    creabim_services::foundation::report_text(&s.soil, s.ground_rd, &c, &t)
}

/// The list of loads.
pub fn load_schedule(model: &Model) -> Schedule {
    use creabim_core::words::tr;
    let s = settings(model);
    let t = tables(model);
    let td = statics::take_down(model, &s, &t);
    let by = statics::Assessment::new(model, &t, &s);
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
                        .design(by.tables(r.id), &cat, snow)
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
            .into_iter()
            .chain(td.s_ad(&t, &s).map(|v| {
                vec![format!(
                    "{} sAd = {} kN/m²",
                    tr("Exceptional snow on the ground"),
                    comma(v, 2)
                )]
            }))
            .collect()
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
    let by = statics::Assessment::new(model, &t, &s);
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
                    // the roof's H went down instead (STN EN 1991-1-1, 3.3.2(1))
                    r.map_or("—".into(), |r| {
                        if tr.h_not_snow {
                            "— (H)".into()
                        } else {
                            o(r.r.s)
                        }
                    }),
                    r.and_then(|r| r.wind).map_or_else(
                        || "doplní sa z normy".to_string(),
                        |w| format!("+{} / {}", comma(w.push, 2), comma(w.lift, 2)),
                    ),
                    r.and_then(|r| r.r.design(by.tables(tr.id), "H", snow))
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
/// share's support and area written in its middle; with `reactions`, the
/// trusses' reactions on the walls in short.
pub fn plan_items(
    model: &Model,
    level: creabim_core::ElementId,
    mm: f64,
    reactions: bool,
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
    // each truss's reactions at its supports on this level's walls (unless
    // the view writes them in full, [`reaction_items`])
    for tr in td.trusses.iter().filter(|_| reactions) {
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

/// Letter height of the reactions in the roof framing drawing, paper
/// mm: read at 1:50 (George 2026-12-12: "čitateľné v mierke 1:50").
pub const REACTION_SIZE: f64 = 2.0;

/// What a truss's reaction on a wall or beam reads, line by line:
/// characteristic kN as the table "Reakcie priehradových väzníkov" has
/// them; the wind's push and lift, "kotviť" where it lifts; and what goes
/// down into the support when the continuous beam's reaction is not it.
/// With `h_not_snow` the roof's imposed load H went down instead of the
/// snow (STN EN 1991-1-1, 3.3.2(1)): Sk says so instead of a bare 0.
pub fn reaction_lines(mark: &str, r: &statics::Reaction, h_not_snow: bool) -> Vec<String> {
    let o = |v: Option<f64>| v.map_or("—".to_string(), |x| comma(x, 2));
    let cases = |l: &statics::Load| {
        let mut s = format!("Gk {}", comma(l.g, 2));
        if let Some(q) = l.q {
            s.push_str(&format!(" · Qk {}", comma(q, 2)));
        }
        if h_not_snow {
            s.push_str(" kN · Sk: rozhoduje H");
        } else {
            s.push_str(&format!(" · Sk {} kN", o(l.s)));
        }
        s
    };
    let mut lines = vec![format!("{mark}: {}", cases(&r.r))];
    let pulls = r.r.g < -0.005;
    match r.wind {
        Some(w) => {
            let mut s = format!("Wk +{} / {} kN", comma(w.push, 2), comma(w.lift, 2));
            if let Some(f) = w.uplift_ed {
                s.push_str(&format!(" · kotviť Fd {} kN", comma(f, 2)));
            } else if pulls {
                s.push_str(" · ťah, kotviť");
            }
            lines.push(s);
        }
        None if pulls => lines.push("ťah, kotviť".into()),
        None => {}
    }
    let d = &r.down;
    if (d.g - r.r.g).abs() > 0.005
        || (d.q.unwrap_or(0.0) - r.r.q.unwrap_or(0.0)).abs() > 0.005
        || (d.s.unwrap_or(0.0) - r.r.s.unwrap_or(0.0)).abs() > 0.005
    {
        lines.push(format!("do podpory {}", cases(d)));
    }
    lines
}

/// Do two convex quadrilaterals overlap (separating axes)?
fn quads_overlap(a: &[glam::DVec2; 4], b: &[glam::DVec2; 4]) -> bool {
    for q in [a, b] {
        for i in 0..4 {
            let e = q[(i + 1) % 4] - q[i];
            let axis = e.perp();
            if axis.length_squared() < 1e-24 {
                continue;
            }
            let span = |p: &[glam::DVec2; 4]| {
                p.iter()
                    .map(|v| v.dot(axis))
                    .fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
            };
            let (a0, a1) = span(a);
            let (b0, b1) = span(b);
            if a1 <= b0 || b1 <= a0 {
                return false;
            }
        }
    }
    true
}

/// The roof trusses' support reactions in the plan `view` (George
/// 2026-12-12, the statics engineer's input): on each wall, beam or
/// column a truss of the plan's level stands on (or that stands on the
/// level), a block of text along the truss beside the support, its
/// letters [`REACTION_SIZE`] on paper. The blocks are laid out clear of
/// each other: beside the truss, the other side of it, then further in
/// along it; one dragged ([`creabim_core::View::label_moves`]) keeps
/// where it was put, with a leader back to its support. `mm` is drawing
/// units per paper mm; the blocks keep off the texts of `drawn` too.
pub fn reaction_items(
    model: &Model,
    view: creabim_core::ElementId,
    mm: f64,
    drawn: &[crate::plan::PlanItem],
) -> Vec<crate::plan::PlanItem> {
    use crate::annotation::{Annotation, Shape, TextLook};
    use crate::plan::PlanItem;
    use creabim_core::truss::SupportKind;
    use creabim_core::{ElementKind, ViewKind};
    use glam::DVec2;
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return vec![];
    };
    let ViewKind::Plan { level, .. } = v.kind else {
        return vec![];
    };
    // no trusses, no take-down
    if !model.iter().any(|e| creabim_core::truss::of(e).is_some()) {
        return vec![];
    }
    let td = statics::take_down(model, &settings(model), &tables(model));
    let on_level = |id: creabim_core::ElementId| match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Wall(w)) => w.level == level,
        Some(ElementKind::Beam(b)) => b.level == level,
        Some(ElementKind::Column(c)) => c.level == level,
        _ => false,
    };
    let look = TextLook {
        size: REACTION_SIZE,
        rgb: Some(LOAD_GREEN),
        back: true,
        ..TextLook::default()
    };
    let step = look.size * 1.5 * mm;
    // the background patch's reach past a line's middle, and past its ends
    let half = look.size * 0.75 * mm;
    let pad = 0.5 * mm;
    struct Block {
        truss: creabim_core::ElementId,
        n: u32,
        sup: DVec2,
        text: String,
        // reading direction and "up" of its lines
        u: DVec2,
        w: f64,
        h: f64,
        // along the truss toward its middle, and square to it
        inward: DVec2,
        side: DVec2,
        room: f64,
    }
    let mut blocks = vec![];
    for tr in &td.trusses {
        let Some(e) = model.get(tr.id) else {
            continue;
        };
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        let len = b.start.distance(b.end);
        if len < 1e-6 {
            continue;
        }
        let dir = (b.end - b.start) / len;
        let own = b.level == level;
        // numbered as written, for where each was dragged
        let mut k = 0;
        for r in &tr.reactions {
            // on walls and beams: a jack's on its girder is the maker's
            if r.kind == SupportKind::Truss || !(own || on_level(r.onto)) {
                continue;
            }
            k += 1;
            let lines = reaction_lines(&tr.name, r, tr.h_not_snow);
            let w = lines.iter().map(|l| look.width(l)).fold(0.0, f64::max) * mm;
            let h = (lines.len() as f64 - 1.0) * step + 2.0 * half;
            let inward = if r.t <= len / 2.0 { dir } else { -dir };
            let (a, _) = crate::annotation::upright(inward.to_angle());
            // as far in as the truss runs on from the support
            let room = if r.t <= len / 2.0 { len - r.t } else { r.t };
            blocks.push(Block {
                truss: tr.id,
                n: k - 1,
                sup: r.at,
                text: lines.join("\n"),
                u: DVec2::from_angle(a),
                w: w + 2.0 * pad,
                h,
                inward,
                side: dir.perp(),
                room,
            });
        }
    }
    let quad = |c: DVec2, u: DVec2, w: f64, h: f64| {
        let (x, y) = (u * w / 2.0, u.perp() * h / 2.0);
        [c - x - y, c + x - y, c + x + y, c - x + y]
    };
    // clear of the truss's line and of the support's mark
    let gap = 1.0 * mm;
    let along = 2.0 * mm;
    // the drawing's texts (marks, levels): kept off
    let mut placed: Vec<[DVec2; 4]> = drawn
        .iter()
        .filter_map(|it| crate::declutter::text_box(it, mm))
        .map(|(t, _)| {
            [
                t.lo,
                DVec2::new(t.hi.x, t.lo.y),
                t.hi,
                DVec2::new(t.lo.x, t.hi.y),
            ]
        })
        .collect();
    let mut items = vec![];
    // the leaders under every block's background, not over another's text
    let mut leaders = vec![];
    // the short ones (jacks in a hip's corner) first: the long ones have
    // room to slide along
    blocks.sort_by(|a, b| a.room.total_cmp(&b.room));
    for b in &blocks {
        let centre =
            |g: f64, s: f64| b.sup + b.inward * (g + b.w / 2.0) + b.side * s * (gap + b.h / 2.0);
        let free = |c: DVec2| {
            let q = quad(c, b.u, b.w, b.h);
            !placed.iter().any(|p| quads_overlap(p, &q))
        };
        let first = centre(gap, 1.0);
        let tries = ((b.room - b.w) / along).ceil().clamp(0.0, 40.0) as i32;
        let beside = (0..=tries)
            .flat_map(|i| [1.0, -1.0].map(|s| centre(gap + i as f64 * along, s)))
            .find(|c| free(*c));
        // no room beside its truss: the nearest clear spot, with a leader
        let home = beside
            .or_else(|| {
                (1..=30).find_map(|r| {
                    let n = 8 * r.min(4);
                    (0..n)
                        .map(|i| {
                            first
                                + DVec2::from_angle(i as f64 / n as f64 * std::f64::consts::TAU)
                                    * (r as f64 * along)
                        })
                        .find(|c| free(*c))
                })
            })
            .unwrap_or(first);
        placed.push(quad(home, b.u, b.w, b.h));
        let by = v
            .label_moves
            .iter()
            .find(|m| m.of == b.truss && m.n == b.n)
            .map_or(DVec2::ZERO, |m| m.by);
        let c = home + by * mm;
        let corners = quad(c, b.u, b.w, b.h);
        // the first line's middle, at the block's reading start
        let at = c - b.u * (b.w / 2.0 - pad) + b.u.perp() * (b.h / 2.0 - half);
        items.push(PlanItem::Annotation {
            id: b.truss,
            item: Box::new(Annotation {
                shape: Shape::Note {
                    at,
                    leader: None,
                    elbow: None,
                    angle: b.u.to_angle(),
                },
                text: b.text.clone(),
                look,
                mm,
            }),
        });
        // put further off: a leader back to its support, and the
        // support's dot
        let from = corners
            .iter()
            .copied()
            .chain((0..4).map(|i| (corners[i] + corners[(i + 1) % 4]) / 2.0))
            .min_by(|p, q| p.distance(b.sup).total_cmp(&q.distance(b.sup)))
            .unwrap_or(c);
        if from.distance(b.sup) > 3.0 * mm {
            leaders.push(PlanItem::Curve {
                id: b.truss,
                points: vec![from, b.sup],
                rgb: LOAD_GREEN,
                dashed: false,
                width: 0.0,
            });
            let r = 0.4 * mm;
            leaders.push(PlanItem::Curve {
                id: b.truss,
                points: (0..=12)
                    .map(|i| b.sup + DVec2::from_angle(i as f64 / 12.0 * std::f64::consts::TAU) * r)
                    .collect(),
                rgb: LOAD_GREEN,
                dashed: false,
                width: 0.0,
            });
        }
    }
    leaders.extend(items);
    leaders
}

/// The reactions written by [`reaction_items`] in a drawing's `items`:
/// of which truss, their number among its own (as
/// [`creabim_core::LabelMove::n`] keeps them), and the patches of their
/// lines, to find one under the pointer.
pub fn reaction_labels(
    model: &Model,
    items: &[crate::plan::PlanItem],
) -> Vec<(creabim_core::ElementId, u32, Vec<[glam::DVec2; 4]>)> {
    use crate::annotation::Shape;
    use crate::plan::PlanItem;
    let mut count: std::collections::HashMap<creabim_core::ElementId, u32> = Default::default();
    let mut out = vec![];
    for it in items {
        let PlanItem::Annotation { id, item } = it else {
            continue;
        };
        if !matches!(item.shape, Shape::Note { .. })
            || item.look.rgb != Some(LOAD_GREEN)
            || !item.look.back
            || (item.look.size - REACTION_SIZE).abs() > 1e-9
            || !model
                .get(*id)
                .is_some_and(|e| creabim_core::truss::of(e).is_some())
        {
            continue;
        }
        let n = count.entry(*id).or_default();
        let marks = item.marks(item.mm);
        out.push((*id, *n, item.back_patches(&marks, item.mm)));
        *n += 1;
    }
    out
}

/// Is `p` in one of `patches`, grown by `pad`?
pub fn in_patches(patches: &[[glam::DVec2; 4]], p: glam::DVec2, pad: f64) -> bool {
    patches.iter().any(|q| {
        let c = q.iter().copied().sum::<glam::DVec2>() / 4.0;
        let g: Vec<glam::DVec2> = q
            .iter()
            .map(|v| *v + (*v - c).normalize_or_zero() * pad)
            .collect();
        let mut sign = 0.0;
        (0..4).all(|i| {
            let s = (g[(i + 1) % 4] - g[i]).perp_dot(p - g[i]);
            if s.abs() < 1e-15 {
                return true;
            }
            if sign == 0.0 {
                sign = s.signum();
                true
            } else {
                s.signum() == sign
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_services::statics::{Load, Reaction, WindReaction};
    use glam::DVec2;

    fn reaction(g: f64, down: f64, lift: Option<f64>) -> Reaction {
        Reaction {
            onto: creabim_core::ElementId::new(),
            onto_name: "Stena 08".into(),
            kind: creabim_core::truss::SupportKind::Wall,
            t: 0.8,
            at: DVec2::ZERO,
            r: Load {
                g,
                q: Some(4.2),
                s: None,
            },
            down: Load {
                g: down,
                q: Some(4.2),
                s: None,
            },
            wind: Some(WindReaction {
                push: 0.67,
                lift: -4.01,
                uplift_ed: lift,
            }),
        }
    }

    #[test]
    fn a_reaction_reads_as_the_table_has_it() {
        // George 2026-12-12: the statics engineer's input in the drawing
        let l = reaction_lines("V-01", &reaction(5.99, 5.99, None), false);
        assert_eq!(
            l,
            vec![
                "V-01: Gk 5,99 · Qk 4,20 · Sk — kN".to_string(),
                "Wk +0,67 / -4,01 kN".to_string(),
            ]
        );
        // lifted by the wind: anchored; the continuous beam's reaction
        // not what goes down: that too
        let l = reaction_lines("V-01", &reaction(-10.73, 2.11, Some(-11.06)), false);
        assert_eq!(l[1], "Wk +0,67 / -4,01 kN · kotviť Fd -11,06 kN");
        assert_eq!(l[2], "do podpory Gk 2,11 · Qk 4,20 · Sk — kN");
        // the roof's H larger than its snow (George 2026-12-13): said so
        let l = reaction_lines("V-01", &reaction(5.99, 5.99, None), true);
        assert_eq!(l[0], "V-01: Gk 5,99 · Qk 4,20 kN · Sk: rozhoduje H");
    }

    #[test]
    fn blocks_side_by_side_do_not_overlap() {
        let q = |x: f64| {
            [
                DVec2::new(x, 0.0),
                DVec2::new(x + 1.0, 0.0),
                DVec2::new(x + 1.0, 1.0),
                DVec2::new(x, 1.0),
            ]
        };
        assert!(!quads_overlap(&q(0.0), &q(1.0)));
        assert!(quads_overlap(&q(0.0), &q(0.5)));
        // a turned one across the corner
        let d = [
            DVec2::new(0.9, 0.5),
            DVec2::new(1.4, 0.0),
            DVec2::new(1.9, 0.5),
            DVec2::new(1.4, 1.0),
        ];
        assert!(quads_overlap(&q(0.0), &d));
        assert!(in_patches(&[q(0.0)], DVec2::new(0.5, 0.5), 0.0));
        assert!(!in_patches(&[q(0.0)], DVec2::new(1.5, 0.5), 0.1));
    }
}
