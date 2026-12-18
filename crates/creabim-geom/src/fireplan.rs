//! The fire safety (PBS) floor plan: what the drawing of a storey for the
//! fire safety design draws over the architect's plan, in the symbols of
//! the legend of fire protection George uses (pbs/znacky-po) and as his
//! sample of a family house draws them (creabim/pbs-vzory-rd, 1NP.pdf):
//!
//! - each fire zone's boundary, a magenta line of a long dash and a dot
//!   ("hranica požiarneho úseku") along the inside of its rooms where the
//!   room beyond is outside or in another zone;
//! - the zone's code once a storey, underlined, in its largest room;
//! - the fire resistance STN 92 0201-2 table 5 asks of the outer walls
//!   (REW, items 2 and 14) and of the walls between zones (REI, items 1
//!   and 12) on green leaders;
//! - the escape route's direction through each door ("—<—") and the
//!   exits to the open air ("<— — —").
//!
//! Every requirement comes from the designer's parameter tables; with
//! none, its tag is left out (Kontrola PBS says what is missing).

use crate::plan::{PlanItem, PlanView};
use creabim_core::words::tr;
use creabim_core::{ElementId, ElementKind, Model, OpeningKind};
use glam::DVec2;
use std::collections::{BTreeMap, VecDeque};

/// The zone boundary and code, red (George 2026-12-04; the sample's
/// were magenta).
pub const BOUNDARY: [f32; 3] = [1.0, 0.0, 0.0];
/// The fire resistance asked, green as in the sample.
pub const NEED: [f32; 3] = [0.0, 0.6, 0.0];
/// The escape routes, red as the boundary (George 2026-12-04).
pub const INK: [f32; 3] = [1.0, 0.0, 0.0];

/// Paper sizes, mm: the boundary's long dash, gap and dot and its
/// width; the escape marks' width; the code's height; a tag's height and
/// leader. The boundary and the escape marks bold, to stand out of the
/// plan (George 2026-12-04: "omnoho výraznejšie, hrubšie"); the sample's
/// escape marks are about 1 mm wide.
const DASH: f64 = 8.0;
const GAP: f64 = 1.6;
const DOT: f64 = 0.7;
pub const BOUNDARY_WIDTH: f64 = 0.7;
pub const ESCAPE_WIDTH: f64 = 1.0;
const CODE: f64 = 5.0;
const TAG: f64 = 2.5;
const LEADER: f64 = 6.0;

/// A room of the storey: its outline and its zone's code ("" none).
struct Space {
    id: ElementId,
    outline: Vec<DVec2>,
    zone: String,
    at: DVec2,
    /// A balcony, loggia or terrace: the open air.
    open: bool,
}

fn spaces(model: &Model, level: ElementId) -> Vec<Space> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Room(r) if r.level == level => {
                let s = creabim_core::room::shape(model, e.id)?;
                // a balcony, loggia or terrace is the open air, in no zone
                let open = creabim_core::room::is_open_air(&e.name, r);
                (s.outline.len() >= 3).then(|| Space {
                    id: e.id,
                    outline: s.outline,
                    zone: if open {
                        String::new()
                    } else {
                        r.fire_zone.trim().to_string()
                    },
                    at: r.at,
                    open,
                })
            }
            _ => None,
        })
        .collect()
}

fn space_at(spaces: &[Space], p: DVec2) -> Option<usize> {
    spaces
        .iter()
        .position(|s| creabim_core::polygon::contains(&s.outline, p))
}

/// A wall of the storey: its box, run on at its ends by half its
/// thickness to take in the corners it joins at; its run; the middle of
/// its core (its load-bearing layers) across it, left of the run
/// positive; and where its doors, windows and holes break it, along it.
struct WallBox {
    outline: Vec<DVec2>,
    start: DVec2,
    dir: DVec2,
    core: f64,
    gaps: Vec<(f64, f64)>,
}

fn wall_boxes(model: &Model, level: ElementId) -> Vec<WallBox> {
    let mut gaps: BTreeMap<ElementId, Vec<(f64, f64)>> = BTreeMap::new();
    for e in model.iter() {
        if let ElementKind::Opening(o) = &e.kind {
            if o.kind != OpeningKind::Niche {
                gaps.entry(o.host)
                    .or_default()
                    .push((o.offset, o.offset + o.width));
            }
        }
    }
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) if w.level == level && w.start.distance(w.end) > 1e-6 => {
                let d = (w.end - w.start).normalize();
                let (n, t) = (d.perp() * w.thickness / 2.0, d * w.thickness / 2.0);
                let (a, b) = (w.start - t, w.end + t);
                let (lo, hi) = creabim_core::walls::core_span(model, w);
                Some(WallBox {
                    outline: vec![a + n, b + n, b - n, a - n],
                    start: w.start,
                    dir: d,
                    core: (lo + hi) / 2.0,
                    gaps: gaps.remove(&e.id).unwrap_or_default(),
                })
            }
            _ => None,
        })
        .collect()
}

/// The zone beyond the edge of room `own` at `p`, looking `out`: of the
/// first room found within a metre (a wall's thickness), "" for the
/// open air; none where the look stays inside a wall (the side of a
/// door's reveal), which bounds nothing.
fn zone_beyond(
    spaces: &[Space],
    walls: &[WallBox],
    own: usize,
    p: DVec2,
    out: DVec2,
) -> Option<String> {
    for k in 1..=20 {
        let q = p + out * (k as f64 * 0.05);
        if let Some(j) = space_at(spaces, q) {
            if j != own || k > 1 {
                return Some(spaces[j].zone.clone());
            }
        }
    }
    let end = p + out;
    (!walls
        .iter()
        .any(|w| creabim_core::polygon::contains(&w.outline, end)))
    .then(String::new)
}

/// A line of a long dash and a dot from `a` to `b` in `rgb`, its dashes
/// at paper size (`mm` units a paper millimetre).
pub fn dash_dot(items: &mut Vec<PlanItem>, id: ElementId, a: DVec2, b: DVec2, mm: f64) {
    let len = a.distance(b);
    if len < 1e-9 {
        return;
    }
    let dir = (b - a) / len;
    let mut t = 0.0;
    let mut piece = |from: f64, to: f64| {
        let to = to.min(len);
        if to > from {
            items.push(PlanItem::Curve {
                id,
                points: vec![a + dir * from, a + dir * to],
                rgb: BOUNDARY,
                dashed: false,
                width: BOUNDARY_WIDTH,
            });
        }
    };
    while t < len {
        piece(t, t + DASH * mm);
        t += (DASH + GAP) * mm;
        if t >= len {
            break;
        }
        piece(t, t + DOT * mm);
        t += (DOT + GAP) * mm;
    }
}

/// The zones' boundaries on a storey: in the middle of the walls'
/// core, where the room beyond is in another zone or there is none, and
/// broken where a door, window or hole is, as in the sample (George
/// 2026-12-04: "čiara nemá byť v strede steny?"). A wall between two
/// zones is drawn once, from the side of the zone first by its code.
fn boundaries(items: &mut Vec<PlanItem>, spaces: &[Space], walls: &[WallBox], mm: f64) {
    const NONE: usize = usize::MAX;
    for (i, s) in spaces.iter().enumerate() {
        if s.zone.is_empty() {
            continue;
        }
        let o = &s.outline;
        let n = o.len();
        let ccw = creabim_core::polygon::signed_area2(o) > 0.0;
        // each edge's runs on the border: (from, to) along it and the wall
        let mut edges: Vec<Vec<(f64, f64, usize)>> = vec![vec![]; n];
        for (k, runs) in edges.iter_mut().enumerate() {
            let (a, b) = (o[k], o[(k + 1) % n]);
            let len = a.distance(b);
            if len < 1e-6 {
                continue;
            }
            let dir = (b - a) / len;
            let out = if ccw { -dir.perp() } else { dir.perp() };
            let steps = (len / 0.2).ceil().max(1.0) as usize;
            for st in 0..steps {
                let (t0, t1) = (st as f64 / steps as f64, (st + 1) as f64 / steps as f64);
                let p = a + (b - a) * ((t0 + t1) / 2.0);
                match zone_beyond(spaces, walls, i, p, out) {
                    Some(z) if z != s.zone && (z.is_empty() || s.zone < z) => {}
                    _ => continue,
                }
                let w = walls
                    .iter()
                    .position(|w| creabim_core::polygon::contains(&w.outline, p + out * 0.05))
                    .unwrap_or(NONE);
                match runs.last_mut() {
                    Some(r) if (r.1 - t0).abs() < 1e-9 && r.2 == w => r.1 = t1,
                    _ => runs.push((t0, t1, w)),
                }
            }
        }
        // a run's line: its wall's core middle, or the edge without a wall
        let line = |k: usize, w: usize| -> (DVec2, DVec2) {
            match walls.get(w) {
                Some(w) => (w.start + w.dir.perp() * w.core, w.dir),
                None => (o[k], (o[(k + 1) % n] - o[k]).normalize_or_zero()),
            }
        };
        let meet = |(p, d): (DVec2, DVec2), (q, e): (DVec2, DVec2)| -> Option<DVec2> {
            let den = d.perp_dot(e);
            (den.abs() > 1e-6).then(|| p + d * ((q - p).perp_dot(e) / den))
        };
        for k in 0..n {
            let (a, b) = (o[k], o[(k + 1) % n]);
            let (prev, next) = (&edges[(k + n - 1) % n], &edges[(k + 1) % n]);
            for (j, &(t0, t1, w)) in edges[k].iter().enumerate() {
                let (c, d) = line(k, w);
                let along = |q: DVec2| (q - c).dot(d);
                let (mut u0, mut u1) = (along(a + (b - a) * t0), along(a + (b - a) * t1));
                // at a corner, on to where the next wall's line meets it
                if j == 0 && t0 < 1e-9 {
                    if let Some(&(_, _, pw)) = prev.last().filter(|r| r.1 > 1.0 - 1e-9) {
                        if let Some(x) = meet((c, d), line((k + n - 1) % n, pw)) {
                            if (along(x) - u0).abs() < 1.0 {
                                u0 = along(x);
                            }
                        }
                    }
                }
                if j + 1 == edges[k].len() && t1 > 1.0 - 1e-9 {
                    if let Some(&(_, _, nw)) = next.first().filter(|r| r.0 < 1e-9) {
                        if let Some(x) = meet((c, d), line((k + 1) % n, nw)) {
                            if (along(x) - u1).abs() < 1.0 {
                                u1 = along(x);
                            }
                        }
                    }
                }
                // less the wall's openings: `c` is level with the wall's
                // start, so `u` runs along the wall as their offsets do
                let mut pieces = vec![(u0.min(u1), u0.max(u1))];
                for &(g0, g1) in walls.get(w).map_or(&[][..], |w| &w.gaps[..]) {
                    pieces = pieces
                        .into_iter()
                        .flat_map(|(p0, p1)| {
                            if g1 <= p0 || g0 >= p1 {
                                vec![(p0, p1)]
                            } else {
                                [(p0, g0), (g1, p1)]
                                    .into_iter()
                                    .filter(|(x, y)| y - x > 1e-3)
                                    .collect()
                            }
                        })
                        .collect();
                }
                // drawn the way the room's edge runs
                let forward = u1 >= u0;
                for (p0, p1) in pieces {
                    let (from, to) = if forward { (p0, p1) } else { (p1, p0) };
                    dash_dot(items, s.id, c + d * from, c + d * to, mm);
                }
            }
        }
    }
}

/// A polygon's centroid.
fn centroid(o: &[DVec2]) -> DVec2 {
    let (mut a, mut c) = (0.0, DVec2::ZERO);
    for i in 0..o.len() {
        let (p, q) = (o[i], o[(i + 1) % o.len()]);
        let x = p.perp_dot(q);
        a += x;
        c += (p + q) * x;
    }
    if a.abs() < 1e-12 {
        o.iter().copied().sum::<DVec2>() / o.len().max(1) as f64
    } else {
        c / (3.0 * a)
    }
}

/// A zone's code, underlined, at `at`.
pub fn code_label(items: &mut Vec<PlanItem>, id: ElementId, at: DVec2, code: &str, mm: f64) {
    items.push(PlanItem::Text {
        id,
        at,
        text: code.to_string(),
        size: CODE,
        align: crate::paper::Anchor::Middle,
        mm,
        rgb: Some(BOUNDARY),
        bold: false,
    });
    let w = crate::paper::text_width(code, CODE) * mm;
    let y = at.y - (CODE / 2.0 + 1.0) * mm;
    items.push(PlanItem::Curve {
        id,
        points: vec![DVec2::new(at.x - w / 2.0, y), DVec2::new(at.x + w / 2.0, y)],
        rgb: BOUNDARY,
        dashed: false,
        width: 0.5,
    });
}

/// Each zone's code once on the storey, in its largest room, clear of
/// the room tags `tags` (where the view writes them).
fn codes(
    items: &mut Vec<PlanItem>,
    spaces: &[Space],
    grades: &BTreeMap<String, u32>,
    tags: &[DVec2],
    mm: f64,
) {
    let mut largest: BTreeMap<&str, &Space> = BTreeMap::new();
    let area = |s: &Space| creabim_core::polygon::signed_area2(&s.outline).abs();
    for s in spaces.iter().filter(|s| !s.zone.is_empty()) {
        let e = largest.entry(&s.zone).or_insert(s);
        if area(s) > area(e) {
            *e = s;
        }
    }
    for (code, s) in largest {
        let code = &shown_code(code, grades.get(code).copied());
        let mut mid = centroid(&s.outline);
        if !creabim_core::polygon::contains(&s.outline, mid) {
            mid = s.at;
        }
        // up and down from the middle in steps of 4 mm, the first spot
        // that keeps clear of every tag (a tag is about two lines tall)
        let half = crate::paper::text_width(code, CODE) * mm / 2.0;
        let clear = |c: DVec2| {
            tags.iter()
                .all(|t| (c.y - t.y).abs() > 8.0 * mm || (c.x - t.x).abs() > half + 12.0 * mm)
        };
        let at = (0..=12)
            .map(|k| {
                let step = (k as f64 / 2.0).ceil() * if k % 2 == 1 { 1.0 } else { -1.0 };
                mid + DVec2::Y * step * 4.0 * mm
            })
            .find(|c| creabim_core::polygon::contains(&s.outline, *c) && clear(*c))
            .unwrap_or(mid + DVec2::Y * 8.0 * mm);
        code_label(items, s.id, at, code, mm);
    }
}

/// A zone's code as the drawings write it: with its worked-out grade
/// when the code has none (George 2026-12-04: "veď my to počítame").
pub fn shown_code(code: &str, grade: Option<u32>) -> String {
    match (creabim_core::firecode::parse(code), grade) {
        (Some(mut c), Some(g)) if c.grade.is_none() => {
            c.grade = Some(g);
            c.to_string()
        }
        _ => code.to_string(),
    }
}

/// Where the view `view` writes the tags of the rooms.
fn tag_spots(model: &Model, view: ElementId) -> Vec<DVec2> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Tag(t) if t.view == view => match model.get(t.host).map(|h| &h.kind) {
                Some(ElementKind::Room(r)) => Some(r.at + t.offset),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// A requirement's tag: a leader from `anchor` out along `out`, the text
/// on a line at its end, to the right (to the left for a wall facing
/// left).
pub fn need_tag(
    items: &mut Vec<PlanItem>,
    id: ElementId,
    anchor: DVec2,
    out: DVec2,
    text: &str,
    mm: f64,
) {
    let left = out.x < -0.5;
    let side = if left { -1.0 } else { 1.0 };
    // a slanting leader, as the sample's
    let slant = (out + DVec2::new(side * 0.5, 0.0)).normalize_or_zero();
    let end = anchor + slant * LEADER * mm;
    let w = crate::paper::text_width(text, TAG) * mm + 1.0 * mm;
    let tail = end + DVec2::X * side * w;
    items.push(PlanItem::Curve {
        id,
        points: vec![anchor, end, tail],
        rgb: NEED,
        dashed: false,
        width: 0.0,
    });
    items.push(PlanItem::Text {
        id,
        at: (end + tail) / 2.0 + DVec2::Y * (TAG / 2.0 + 0.6) * mm,
        text: text.to_string(),
        size: TAG,
        align: crate::paper::Anchor::Middle,
        mm,
        rgb: Some(NEED),
        bold: false,
    });
}

/// The grade of each zone the storey's rooms name, worked out once.
fn grades(model: &Model, spaces: &[Space]) -> BTreeMap<String, u32> {
    let risks = crate::firerisk::zones(model);
    let mut out = BTreeMap::new();
    for s in spaces.iter().filter(|s| !s.zone.is_empty()) {
        if out.contains_key(&s.zone) {
            continue;
        }
        if let Some(g) = crate::fireexposure::zone_grade(model, &risks, &s.zone) {
            out.insert(s.zone.clone(), g);
        }
    }
    out
}

/// What the walls must resist: each side of the outer walls once (its
/// longest wall), "REW 30" as table 5 items 2 and 14 ask; each wall
/// between two zones, "REI 30" as items 1 and 12 ask (EI where it does
/// not bear).
fn wall_tags(
    items: &mut Vec<PlanItem>,
    model: &Model,
    level: ElementId,
    spaces: &[Space],
    grades: &BTreeMap<String, u32>,
    mm: f64,
) {
    let zone_of = |p: DVec2| space_at(spaces, p).map(|i| spaces[i].zone.clone());
    // the outer walls: a tag a side and requirement, on the longest wall
    let mut sides: BTreeMap<(usize, String), (f64, ElementId, DVec2, DVec2)> = BTreeMap::new();
    for o in crate::firezones::outer_walls(model) {
        let w = o.wall;
        if w.level != level {
            continue;
        }
        let mid = (w.start + w.end) / 2.0;
        let inside = mid - o.outward * (w.thickness / 2.0 + 0.15);
        let Some(g) = zone_of(inside).and_then(|z| grades.get(&z).copied()) else {
            continue;
        };
        let Some(need) = crate::firegrade::wall_need(model, g, w) else {
            continue;
        };
        let len = w.start.distance(w.end);
        let at = mid + o.outward * (w.thickness / 2.0);
        let e = sides
            .entry((o.facing, need.text()))
            .or_insert((len, o.id, at, o.outward));
        if len > e.0 {
            *e = (len, o.id, at, o.outward);
        }
    }
    for ((_, text), (_, id, at, out)) in sides {
        need_tag(items, id, at, out, &text, mm);
    }
    // the walls between zones
    for e in model.iter() {
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        if w.level != level || w.start.distance(w.end) < 0.3 {
            continue;
        }
        let along = (w.end - w.start).normalize_or_zero();
        let n = along.perp();
        let mid = (w.start + w.end) / 2.0;
        let off = w.thickness / 2.0 + 0.15;
        let (Some(a), Some(b)) = (zone_of(mid + n * off), zone_of(mid - n * off)) else {
            continue;
        };
        if a == b || (a.is_empty() && b.is_empty()) {
            continue;
        }
        // the stricter zone's (5.2.1)
        let Some(g) = [&a, &b]
            .iter()
            .filter_map(|z| grades.get(*z))
            .max()
            .copied()
        else {
            continue;
        };
        let Some((minutes, d1)) = crate::firepen::fire_wall_need(model, level, g) else {
            continue;
        };
        let bearing =
            creabim_core::masonry::is_bearing(model, w, &creabim_core::masonry::rules(model));
        let text = format!(
            "{} {}{}",
            if bearing { "REI" } else { "EI" },
            minutes.round(),
            if d1 { "/D1" } else { "" }
        );
        // the leader up (or right) from the wall
        let out = if n.y < -1e-6 || (n.y.abs() < 1e-6 && n.x < 0.0) {
            -n
        } else {
            n
        };
        need_tag(items, e.id, mid + out * (w.thickness / 2.0), out, &text, mm);
    }
}

/// The escape route's direction ("—<—"), as the fire designer draws it
/// (George 2026-12-18, RD Baláž): 15 mm long through `at`, a dash, a
/// gap, an open chevron pointing `dir`, a gap, a dash, bold.
pub fn escape_arrow(items: &mut Vec<PlanItem>, id: ElementId, at: DVec2, dir: DVec2, mm: f64) {
    let d = dir.normalize_or_zero();
    let p = d.perp();
    let mut stroke = |points: Vec<DVec2>| {
        items.push(PlanItem::Curve {
            id,
            points,
            rgb: INK,
            dashed: false,
            width: ESCAPE_WIDTH,
        })
    };
    // the chevron's tip ahead of the middle, its arms 3 mm back and
    // 5,5 mm across, a dash 2,5 mm past a gap of 1,8 mm each side
    let tip = at + d * 1.5 * mm;
    let back = tip - d * 3.0 * mm;
    stroke(vec![back + p * 2.75 * mm, tip, back - p * 2.75 * mm]);
    stroke(vec![tip + d * 1.8 * mm, tip + d * 4.3 * mm]);
    stroke(vec![back - d * 1.8 * mm, back - d * 4.3 * mm]);
}

/// The way out to the open air ("— — —>"), as the fire designer draws it:
/// from `from` out along `dir`, two dashes, the shaft and the arrow's
/// open head at the far end, bold, 14 mm long.
pub fn exit_arrow(items: &mut Vec<PlanItem>, id: ElementId, from: DVec2, dir: DVec2, mm: f64) {
    let d = dir.normalize_or_zero();
    let p = d.perp();
    let mut stroke = |points: Vec<DVec2>| {
        items.push(PlanItem::Curve {
            id,
            points,
            rgb: INK,
            dashed: false,
            width: ESCAPE_WIDTH,
        })
    };
    let (dash, gap) = (2.5 * mm, 1.5 * mm);
    let mut t = 0.0;
    for _ in 0..2 {
        stroke(vec![from + d * t, from + d * (t + dash)]);
        t += dash + gap;
    }
    let tip = from + d * (t + 6.0 * mm);
    stroke(vec![from + d * t, tip - d * 0.5 * mm]);
    let back = tip - d * 3.0 * mm;
    stroke(vec![back + p * 2.75 * mm, tip, back - p * 2.75 * mm]);
}

/// A door of the storey: where its middle is on the wall's axis, the
/// wall's normal and half thickness, and the rooms on its two sides.
struct Door {
    id: ElementId,
    width: f64,
    mid: DVec2,
    n: DVec2,
    half: f64,
    sides: [Option<usize>; 2],
}

fn doors(model: &Model, level: ElementId, spaces: &[Space]) -> Vec<Door> {
    doors_and(model, level, spaces, false)
}

/// The doors of the storey and, with `holes`, the holes through its walls
/// one walks through (from the floor, at least 1.8 m high): a hose is
/// laid through them as through a door.
fn doors_and(model: &Model, level: ElementId, spaces: &[Space], holes: bool) -> Vec<Door> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        let walk_through =
            holes && o.kind == OpeningKind::Hole && o.sill <= 0.05 && o.height >= 1.8;
        let walk_out = walk_out_width(model, o);
        if o.kind != OpeningKind::Door && !walk_through && walk_out.is_none() {
            continue;
        }
        let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
            continue;
        };
        if w.level != level {
            continue;
        }
        let along = (w.end - w.start).normalize_or_zero();
        let mid = w.start + along * (o.offset + o.width / 2.0);
        let n = along.perp();
        let off = w.thickness / 2.0 + 0.3;
        // a balcony, loggia or terrace is the open air: its door an exit
        let room = |p: DVec2| space_at(spaces, p).filter(|&i| !spaces[i].open);
        out.push(Door {
            id: e.id,
            width: walk_out.unwrap_or(o.width),
            mid,
            n,
            half: w.thickness / 2.0,
            sides: [room(mid + n * off), room(mid - n * off)],
        });
    }
    out
}

/// A window one walks out of as out of a door (a lift-and-slide or
/// sliding door, a door leaf in a glazed wall): from the storey's floor,
/// with a sliding or door leaf down to its bottom; the width of those
/// leaves, m. A turning or tilting window, though down to the floor, is
/// a window (George 2026-12-18: the living room's lift-and-slide door is
/// an exit to the open air, as the fire designer's drawing has it).
fn walk_out_width(model: &Model, o: &creabim_core::Opening) -> Option<f64> {
    use creabim_core::LeafOp;
    if o.kind != OpeningKind::Window || o.sill_from_floor(model) > FLOOR_LEVEL {
        return None;
    }
    let node = o.division.as_ref()?;
    let (fields, _) = node.layout_of(false, o.width, o.height, 0.0);
    let width: f64 = fields
        .iter()
        .filter(|f| {
            matches!(
                f.sash.op,
                LeafOp::SlideLeft
                    | LeafOp::SlideRight
                    | LeafOp::LiftSlideLeft
                    | LeafOp::LiftSlideRight
                    | LeafOp::DoorLeft
                    | LeafOp::DoorRight
            ) && f.y0.min(f.y1) <= 1e-6
        })
        .map(|f| (f.x1 - f.x0).abs())
        .sum();
    (width > 0.0).then_some(width)
}

/// How high above the storey's floor a window may begin and still be
/// walked out of, m: at the floor, as a door.
const FLOOR_LEVEL: f64 = 0.05;

/// The ways between rooms with no wall between them (a room separator,
/// a kitchen open to the living room), as doors with no element: the
/// middle of their shared edge and its length.
fn passages(spaces: &[Space]) -> Vec<Door> {
    let mut shared: BTreeMap<(usize, usize), (DVec2, usize, DVec2)> = BTreeMap::new();
    for (i, s) in spaces.iter().enumerate() {
        if s.open {
            continue;
        }
        let o = &s.outline;
        let n = o.len();
        let ccw = creabim_core::polygon::signed_area2(o) > 0.0;
        for k in 0..n {
            let (a, b) = (o[k], o[(k + 1) % n]);
            let len = a.distance(b);
            if len < 1e-6 {
                continue;
            }
            let dir = (b - a) / len;
            let out = if ccw { -dir.perp() } else { dir.perp() };
            let steps = (len / 0.2).ceil().max(1.0) as usize;
            for st in 0..steps {
                let p = a + (b - a) * ((st as f64 + 0.5) / steps as f64);
                match space_at(spaces, p + out * 0.1) {
                    Some(j) if j > i && !spaces[j].open => {
                        let e = shared.entry((i, j)).or_insert((DVec2::ZERO, 0, out));
                        e.0 += p;
                        e.1 += 1;
                    }
                    _ => {}
                }
            }
        }
    }
    shared
        .into_iter()
        .map(|((i, j), (sum, count, out))| Door {
            id: ElementId::NIL,
            width: count as f64 * 0.2,
            mid: sum / count as f64,
            n: -out,
            half: 0.0,
            sides: [Some(j), Some(i)],
        })
        .collect()
}

/// The rooms of a storey the stairs serve: the way out of a storey with
/// no door to the open air.
fn stair_rooms(model: &Model, level: ElementId, spaces: &[Space]) -> Vec<usize> {
    let sorted = creabim_core::levels::sorted(model);
    let i = sorted.iter().position(|l| l.0 == level);
    let below = i.and_then(|i| i.checked_sub(1)).map(|j| sorted[j].0);
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Stair(s) = &e.kind else {
            continue;
        };
        if s.level != level && Some(s.level) != below {
            continue;
        }
        let dir = DVec2::from_angle(s.direction.to_radians());
        for k in 0..4 {
            if let Some(j) = space_at(spaces, s.start + dir * (k as f64 * 0.8)) {
                if !out.contains(&j) {
                    out.push(j);
                }
            }
        }
    }
    out
}

/// The escape routes: through each door from the room farther from a way
/// out to the one nearer (counted in doors), and out of each door to the
/// open air.
fn escape(items: &mut Vec<PlanItem>, model: &Model, level: ElementId, spaces: &[Space], mm: f64) {
    let mut doors = doors(model, level, spaces);
    doors.extend(passages(spaces));
    let mut far: Vec<Option<usize>> = vec![None; spaces.len()];
    let mut queue = VecDeque::new();
    for d in &doors {
        if let [Some(i), None] | [None, Some(i)] = d.sides {
            far[i] = Some(0);
            queue.push_back(i);
            // out of the building: on the side with no room
            let out = if d.sides[0].is_none() { d.n } else { -d.n };
            exit_arrow(items, d.id, d.mid + out * (d.half + 1.5 * mm), out, mm);
        }
    }
    if queue.is_empty() {
        for i in stair_rooms(model, level, spaces) {
            far[i] = Some(0);
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        let here = far[i].unwrap_or(0);
        for d in &doors {
            let next = match d.sides {
                [Some(a), Some(b)] if a == i => b,
                [Some(a), Some(b)] if b == i => a,
                _ => continue,
            };
            if far[next].is_none() {
                far[next] = Some(here + 1);
                queue.push_back(next);
            }
        }
    }
    for d in &doors {
        let [Some(a), Some(b)] = d.sides else {
            continue;
        };
        let (Some(fa), Some(fb)) = (far[a], far[b]) else {
            continue;
        };
        // marks at doors only, not across an open passage
        if fa == fb || d.id == ElementId::NIL {
            continue;
        }
        // towards the side nearer the way out
        let dir = if fa > fb { -d.n } else { d.n };
        escape_arrow(items, d.id, d.mid, dir, mm);
    }
}

/// The escape routes of a storey, as the report states them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Routes {
    /// The doors to the open air.
    pub exits: Vec<ElementId>,
    /// A storey with none: its routes end at the stairs.
    pub to_stairs: bool,
    /// The doors on the escape routes, with their widths, m: from where
    /// each route starts to its exit. A route from a room under 40 m²
    /// (or one of at most 100 m² within 15 m of its exit, a ≤ 1,1 and at
    /// most 40 persons) starts on the axis of the room's exit, so that
    /// door is where it starts, not on it (vyhl. 94/2004 § 65 ods. 5 b),
    /// c); George 2026-12-04: a bathroom's door is "nie na únikovej
    /// ceste"); from any other room it starts at the room's farthest
    /// place and its exit is on it (§ 65 ods. 5 a)).
    pub doors: Vec<(ElementId, f64)>,
    /// The longest route, m: from its start (§ 65 ods. 5) through the
    /// doors' middles, straight across each room.
    pub longest: Option<f64>,
    /// Rooms no route leads out of.
    pub cut_off: Vec<ElementId>,
}

/// Whether a room's escape route starts on the axis of its exit (vyhl.
/// 94/2004 § 65 ods. 5 b), c)): a room under 40 m², or one of at most
/// 100 m² whose every place is within 15 m of its exit, with a ≤ 1,1 and
/// at most 40 persons. What is not known (a, persons) is not assumed: the
/// route then starts at the room's farthest place (a)).
fn starts_at_door(area: f64, to_exit: f64, a: Option<f64>, persons: Option<f64>) -> bool {
    area < 40.0
        || (area <= 100.0
            && to_exit <= 15.0
            && a.is_some_and(|a| a <= 1.1)
            && persons.is_some_and(|p| p <= 40.0))
}

/// The escape routes of `level`: from every room through its doors to
/// the nearest door to the open air (or, on a storey with none, to the
/// stairs' room).
pub fn routes(model: &Model, level: ElementId) -> Routes {
    routes_by(model, level, false)
}

/// The escape routes of `level` to its stairs' room, whatever doors it
/// has to the open air: an upper storey's door to a balcony or a
/// terrace is no way out to the ground (the evacuation's routes,
/// fireescape).
pub fn routes_to_stairs(model: &Model, level: ElementId) -> Routes {
    routes_by(model, level, true)
}

fn routes_by(model: &Model, level: ElementId, stairs: bool) -> Routes {
    let spaces = spaces(model, level);
    let mut doors = doors(model, level, &spaces);
    doors.extend(passages(&spaces));
    let n = doors.len();
    let outside = |d: &Door| !stairs && matches!(d.sides, [Some(_), None] | [None, Some(_)]);
    let mut out = Routes {
        exits: doors.iter().filter(|d| outside(d)).map(|d| d.id).collect(),
        ..Routes::default()
    };
    let mut dist = vec![f64::INFINITY; n];
    let mut targets = vec![];
    if out.exits.is_empty() {
        out.to_stairs = true;
        targets = stair_rooms(model, level, &spaces);
        for (k, d) in doors.iter().enumerate() {
            if d.sides.iter().flatten().any(|i| targets.contains(i)) {
                dist[k] = 0.0;
            }
        }
    } else {
        for (k, d) in doors.iter().enumerate() {
            if outside(d) {
                dist[k] = 0.0;
            }
        }
    }
    // the shortest way from each door out, through the rooms' doors;
    // each door's next door on its way
    let mut next: Vec<Option<usize>> = vec![None; n];
    let mut done = vec![false; n];
    while let Some(k) = (0..n)
        .filter(|&k| !done[k] && dist[k].is_finite())
        .min_by(|a, b| dist[*a].total_cmp(&dist[*b]))
    {
        done[k] = true;
        for j in 0..n {
            let shared = doors[k]
                .sides
                .iter()
                .flatten()
                .any(|i| doors[j].sides.contains(&Some(*i)));
            if j != k && shared {
                let via = dist[k] + doors[k].mid.distance(doors[j].mid);
                if via < dist[j] {
                    dist[j] = via;
                    next[j] = Some(k);
                }
            }
        }
    }
    let risks = crate::firerisk::zones(model);
    // the doors a route starting inside a room leaves it by
    let mut left_by = vec![false; n];
    for (i, s) in spaces.iter().enumerate() {
        if targets.contains(&i) || s.open {
            continue;
        }
        let own: Vec<usize> = (0..n)
            .filter(|&k| doors[k].sides.contains(&Some(i)) && dist[k].is_finite())
            .collect();
        if own.is_empty() {
            out.cut_off.push(s.id);
            continue;
        }
        // from each corner: the nearest way out and the door it leaves by
        let ways: Vec<(f64, usize, f64)> = s
            .outline
            .iter()
            .map(|v| {
                own.iter()
                    .map(|&k| {
                        (
                            v.distance(doors[k].mid) + dist[k],
                            k,
                            v.distance(doors[k].mid),
                        )
                    })
                    .fold(
                        (f64::INFINITY, own[0], 0.0),
                        |a, b| if b.0 < a.0 { b } else { a },
                    )
            })
            .collect();
        // § 65 ods. 5 b), c): the route starts on the axis of the
        // room's exit; a), otherwise: at its farthest place
        let area = creabim_core::polygon::signed_area2(&s.outline).abs() / 2.0;
        let to_exit = ways.iter().map(|w| w.2).fold(0.0, f64::max);
        let a = risks.iter().find(|r| r.code == s.zone).map(|r| r.a);
        let persons = match model.get(s.id).map(|e| &e.kind) {
            Some(ElementKind::Room(r)) => r.design_count,
            _ => None,
        };
        let at_door = starts_at_door(area, to_exit, a, persons);
        let far = if at_door {
            own.iter().map(|&k| dist[k]).fold(f64::INFINITY, f64::min)
        } else {
            for w in &ways {
                left_by[w.1] = true;
            }
            ways.iter().map(|w| w.0).fold(0.0, f64::max)
        };
        out.longest = Some(out.longest.map_or(far, |l: f64| l.max(far)));
    }
    // on a route: an exit, the next door of another door on the way, or
    // the door a route starting inside a room leaves by
    let passed: Vec<bool> = (0..n)
        .map(|k| next.contains(&Some(k)) || dist[k] == 0.0 || left_by[k])
        .collect();
    out.doors = (0..n)
        .filter(|&k| dist[k].is_finite() && passed[k] && doors[k].id != ElementId::NIL)
        .map(|k| (doors[k].id, doors[k].width))
        .collect();
    out
}

/// The place of a room a hose serves worst (vyhl. 699/2004 § 12 ods. 4,
/// STN 92 0400, 5.7: the farthest place of the zone along the hose's
/// real way): where it is, how far the hose system serving it best is
/// along the way, and how far that one reaches. No hose system reaching
/// the room at all: `distance` infinite.
#[derive(Clone, Debug, PartialEq)]
pub struct Reach {
    pub room: ElementId,
    pub at: DVec2,
    pub distance: f64,
    pub limit: f64,
}

/// How far hose systems at `sources` (their place in plan and how far
/// each reaches, m) reach into the rooms `rooms` of `level`: for each room
/// its place served worst. The way runs as the escape routes are
/// measured: straight across each room, through the middles of its doors
/// (and of the open passages between rooms and the holes one walks
/// through); a room's places are its
/// corners and the middles of its sides, as the farthest place of a
/// room from a door is one of its corners.
pub fn hose_reach(
    model: &Model,
    level: ElementId,
    sources: &[(DVec2, f64)],
    rooms: &[ElementId],
) -> Vec<Reach> {
    let spaces = spaces(model, level);
    let mut doors = doors_and(model, level, &spaces, true);
    doors.extend(passages(&spaces));
    let n = doors.len();
    // each source: the room it stands in and its way to every door
    let ways: Vec<(usize, Vec<f64>, DVec2, f64)> = sources
        .iter()
        .filter_map(|&(p, limit)| {
            let home = space_at(&spaces, p)?;
            let mut dist = vec![f64::INFINITY; n];
            for (k, d) in doors.iter().enumerate() {
                if d.sides.contains(&Some(home)) {
                    dist[k] = p.distance(d.mid);
                }
            }
            let mut done = vec![false; n];
            while let Some(k) = (0..n)
                .filter(|&k| !done[k] && dist[k].is_finite())
                .min_by(|a, b| dist[*a].total_cmp(&dist[*b]))
            {
                done[k] = true;
                for j in 0..n {
                    let shared = doors[k]
                        .sides
                        .iter()
                        .flatten()
                        .any(|i| doors[j].sides.contains(&Some(*i)));
                    if j != k && shared {
                        let via = dist[k] + doors[k].mid.distance(doors[j].mid);
                        if via < dist[j] {
                            dist[j] = via;
                        }
                    }
                }
            }
            Some((home, dist, p, limit))
        })
        .collect();
    let mut out = vec![];
    for (i, sp) in spaces.iter().enumerate() {
        if !rooms.contains(&sp.id) {
            continue;
        }
        let o = &sp.outline;
        let places: Vec<DVec2> = (0..o.len())
            .flat_map(|k| [o[k], (o[k] + o[(k + 1) % o.len()]) / 2.0])
            .collect();
        let own: Vec<usize> = (0..n)
            .filter(|&k| doors[k].sides.contains(&Some(i)))
            .collect();
        // each place: the source serving it best, by what is left of its
        // reach
        let mut worst: Option<Reach> = None;
        for &q in &places {
            let mut best = (f64::INFINITY, f64::INFINITY, 0.0);
            for (home, dist, p, limit) in &ways {
                let d = if *home == i {
                    p.distance(q)
                } else {
                    own.iter()
                        .map(|&k| dist[k] + doors[k].mid.distance(q))
                        .fold(f64::INFINITY, f64::min)
                };
                if d - limit < best.0 {
                    best = (d - limit, d, *limit);
                }
            }
            let r = Reach {
                room: sp.id,
                at: q,
                distance: best.1,
                limit: best.2,
            };
            let over = |r: &Reach| {
                if r.distance.is_finite() {
                    r.distance - r.limit
                } else {
                    f64::INFINITY
                }
            };
            if worst.as_ref().is_none_or(|w| over(&r) > over(w)) {
                worst = Some(r);
            }
        }
        out.extend(worst);
    }
    out
}

/// Everything the fire safety plan `view` of `level` draws over the
/// architect's plan; `mm` is metres to a paper millimetre.
pub fn items(model: &Model, view: ElementId, level: ElementId, mm: f64) -> Vec<PlanItem> {
    let spaces = spaces(model, level);
    let mut out = vec![];
    if spaces.iter().all(|s| s.zone.is_empty()) {
        return out;
    }
    boundaries(&mut out, &spaces, &wall_boxes(model, level), mm);
    let grades = grades(model, &spaces);
    codes(&mut out, &spaces, &grades, &tag_spots(model, view), mm);
    wall_tags(&mut out, model, level, &spaces, &grades, mm);
    escape(&mut out, model, level, &spaces, mm);
    out
}

/// How many zones a storey has: a storey of two or more washes its rooms
/// by zone, one of a single zone needs no wash (the sample).
pub fn zones_on(model: &Model, level: ElementId) -> usize {
    let mut codes: Vec<&str> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Room(r) if r.level == level && !r.fire_zone.trim().is_empty() => {
                Some(r.fire_zone.trim())
            }
            _ => None,
        })
        .collect();
    codes.sort_unstable();
    codes.dedup();
    codes.len()
}

/// The legend of the fire safety plans, in paper millimetres, its top
/// left corner at the origin: each symbol the plans draw, as George's
/// legend of fire protection symbols names it.
pub fn legend(view: ElementId, title: &str, model: &Model) -> PlanView {
    const HEAD: f64 = 5.0;
    const TEXT: f64 = 2.2;
    const LINE: f64 = 3.4;
    const INDENT: f64 = 26.0;
    const SAMPLE: f64 = 20.0;
    const WIDTH: f64 = 90.0;
    let mut items = vec![];
    let text = |items: &mut Vec<PlanItem>, at: DVec2, t: &str, size: f64| {
        items.push(PlanItem::Text {
            id: view,
            at,
            text: t.to_string(),
            size,
            align: crate::paper::Anchor::Start,
            mm: 1.0,
            rgb: None,
            bold: false,
        })
    };
    // the words of a row from `y` down, wrapped; how far down they go
    let words = |items: &mut Vec<PlanItem>, y: f64, what: &str| -> f64 {
        let lines = crate::joinerylist::wrap(&tr(what), WIDTH, TEXT);
        for (k, l) in lines.iter().enumerate() {
            text(items, DVec2::new(INDENT, y - k as f64 * LINE), l, TEXT);
        }
        (lines.len().max(1) - 1) as f64 * LINE
    };
    text(&mut items, DVec2::new(0.0, 5.0), title, HEAD);
    let mut y = -4.0;
    // the zone's boundary
    dash_dot(
        &mut items,
        view,
        DVec2::new(0.0, y),
        DVec2::new(SAMPLE, y),
        1.0,
    );
    y -= words(
        &mut items,
        y,
        "fire zone boundary (fire separating construction)",
    ) + 9.0;
    // a zone's code: the first the model has, no wider than the sample
    let code = crate::firezones::zones(model)
        .first()
        .map_or("N01.01-I".to_string(), |z| {
            let risks = crate::firerisk::zones(model);
            shown_code(
                &z.code,
                crate::fireexposure::zone_grade(model, &risks, &z.code),
            )
        });
    let size = CODE.min(CODE * SAMPLE / crate::paper::text_width(&code, CODE));
    let w = crate::paper::text_width(&code, size);
    items.push(PlanItem::Text {
        id: view,
        at: DVec2::new(SAMPLE / 2.0, y),
        text: code,
        size,
        align: crate::paper::Anchor::Middle,
        mm: 1.0,
        rgb: Some(BOUNDARY),
        bold: false,
    });
    let uy = y - (size / 2.0 + 1.0);
    items.push(PlanItem::Curve {
        id: view,
        points: vec![
            DVec2::new(SAMPLE / 2.0 - w / 2.0, uy),
            DVec2::new(SAMPLE / 2.0 + w / 2.0, uy),
        ],
        rgb: BOUNDARY,
        dashed: false,
        width: 0.5,
    });
    y -= words(
        &mut items,
        y,
        "fire zone code (N above ground, P under ground) and its fire safety grade",
    ) + 12.0;
    // the requirements the plans tag: the tag's words level with the row's
    for (tag, what) in [
        (
            "REW 30",
            "fire resistance required of the outer walls, minutes",
        ),
        (
            "REI 30",
            "fire resistance required of the fire separating walls, minutes",
        ),
    ] {
        let slant = (DVec2::Y + DVec2::new(0.5, 0.0)).normalize();
        let rise = slant.y * LEADER + TAG / 2.0 + 0.6;
        need_tag(
            &mut items,
            view,
            DVec2::new(1.0, y - rise),
            DVec2::Y,
            tag,
            1.0,
        );
        y -= words(&mut items, y, what) + 11.0;
    }
    y -= 1.0;
    // pointing on, as the fire designer's legend has them
    escape_arrow(&mut items, view, DVec2::new(SAMPLE / 2.0, y), DVec2::X, 1.0);
    y -= words(&mut items, y, "escape route, its direction") + 8.0;
    exit_arrow(
        &mut items,
        view,
        DVec2::new(SAMPLE / 2.0 - 7.0, y),
        DVec2::X,
        1.0,
    );
    y -= words(&mut items, y, "escape route, the exit to the open air") + 9.0;
    // the fire equipment the model has, in the legend's symbols
    use creabim_core::objects::{FireAgent, FireKind, SymbolItem};
    let mut kinds: Vec<(bool, FireAgent)> = vec![];
    for e in model.iter() {
        if let Some(f) = creabim_core::objects::type_of(model, e).and_then(|t| t.fire.as_ref()) {
            let k = (f.kind != FireKind::Extinguisher, f.agent);
            let k = if k.0 { (true, FireAgent::Water) } else { k };
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        }
    }
    kinds.sort_by_key(|k| (!k.0, k.1 as u8));
    for (hose, agent) in kinds {
        let (symbol, what) = if hose {
            (
                creabim_core::catalogue::fire::hose_symbol(),
                "hose device: hose reel (wall hydrant)",
            )
        } else {
            (
                creabim_core::catalogue::fire::extinguisher_symbol(agent),
                match agent {
                    FireAgent::Powder => "portable fire extinguisher, powder",
                    FireAgent::Water => "portable fire extinguisher, water",
                    FireAgent::Co2 => "portable fire extinguisher, CO2 (snow)",
                    FireAgent::Foam => "portable fire extinguisher, foam",
                },
            )
        };
        // the symbol 8 mm wide on paper, its base line under the words
        let k = 16.0;
        let at = |p: DVec2| DVec2::new(SAMPLE / 2.0 + p.x * k, y - 2.0 - p.y * k);
        for it in symbol {
            match it {
                SymbolItem::Fill(pts) => items.push(PlanItem::Shade {
                    id: view,
                    points: pts.into_iter().map(at).collect(),
                    rgb: [0.0, 0.0, 0.0],
                }),
                other => {
                    for (a, b) in other.segments() {
                        items.push(PlanItem::Curve {
                            id: view,
                            points: vec![at(a), at(b)],
                            rgb: [0.0, 0.0, 0.0],
                            dashed: false,
                            width: 0.25,
                        });
                    }
                }
            }
        }
        y -= words(&mut items, y, what) + 9.0;
    }
    PlanView { items }
}

/// Is `view` the legend of the fire safety plans?
pub fn is_legend(model: &Model, view: ElementId) -> bool {
    matches!(model.get(view).map(|e| &e.kind), Some(ElementKind::View(v)) if is_legend_view(v))
}

/// Is `v` the legend of the fire safety plans: a legend of services
/// with the fire zones on?
pub fn is_legend_view(v: &creabim_core::View) -> bool {
    matches!(
        v.kind,
        creabim_core::ViewKind::Schedule {
            category: creabim_core::ScheduleCategory::ServicesLegend,
            ..
        }
    ) && v.fire_zones
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Element, Transaction};

    /// The starter house with its rooms in `code`'s zone.
    fn zoned(code: impl Fn(usize) -> &'static str) -> Model {
        let mut m = creabim_core::starter::starter_house();
        let rooms: Vec<Element> = m
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Room(_)))
            .cloned()
            .collect();
        let mut tx = Transaction::new("zones");
        for (i, old) in rooms.into_iter().enumerate() {
            let mut now = old.clone();
            if let ElementKind::Room(r) = &mut now.kind {
                r.fire_zone = code(i).into();
            }
            tx = tx.replace(old, now);
        }
        tx.apply(&mut m).unwrap();
        m
    }

    /// The storey of the first room.
    fn first_level(m: &Model) -> ElementId {
        m.iter()
            .find_map(|e| match &e.kind {
                ElementKind::Room(r) => Some(r.level),
                _ => None,
            })
            .unwrap()
    }

    fn texts(items: &[PlanItem]) -> Vec<String> {
        items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_storey_of_one_zone_has_its_boundary_code_and_ways_out() {
        let m = zoned(|_| "N01.01-I");
        let level = first_level(&m);
        assert_eq!(zones_on(&m, level), 1);
        let items = items(&m, ElementId::NIL, level, 0.05);
        // its code once, however many rooms
        let codes = texts(&items)
            .into_iter()
            .filter(|t| t == "N01.01-I")
            .count();
        assert_eq!(codes, 1);
        // the boundary: bold red dashes round the outside only, in the
        // middle of the walls (George 2026-12-04)
        let boundary: Vec<&Vec<DVec2>> = items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Curve {
                    points, rgb, width, ..
                } if *rgb == BOUNDARY && *width == BOUNDARY_WIDTH => Some(points),
                _ => None,
            })
            .collect();
        assert!(boundary.len() > 10, "{}", boundary.len());
        let walls = wall_boxes(&m, level);
        for points in &boundary {
            let mid = (points[0] + points[points.len() - 1]) / 2.0;
            assert!(
                walls
                    .iter()
                    .any(|w| creabim_core::polygon::contains(&w.outline, mid)),
                "{mid:?} off the walls"
            );
        }
        // the entrance leads out to the open air, in bold marks
        let escape = items
            .iter()
            .filter(|i| matches!(i, PlanItem::Curve { width, .. } if *width == ESCAPE_WIDTH))
            .count();
        assert!(escape >= 5, "{escape}");
    }

    #[test]
    fn a_storey_without_zones_draws_nothing() {
        let m = creabim_core::starter::starter_house();
        assert!(items(&m, ElementId::NIL, first_level(&m), 0.05).is_empty());
    }

    #[test]
    fn two_zones_are_parted_by_their_boundary() {
        let one = zoned(|_| "N01.01-I");
        // the first room of the storey in a zone of its own
        let two = zoned(|i| if i == 0 { "N01.02-I" } else { "N01.01-I" });
        let count = |m: &Model| {
            items(m, ElementId::NIL, first_level(m), 0.05)
                .iter()
                .filter(|i| matches!(i, PlanItem::Curve { width, .. } if *width == BOUNDARY_WIDTH))
                .count()
        };
        assert_eq!(zones_on(&two, first_level(&two)), 2);
        // the wall between them is a boundary now
        assert!(count(&two) > count(&one));
    }

    /// The drawing set gives a storey with fire zones its PBS plan
    /// beside the PBS legend, in the annexes (E00_PBS).
    #[test]
    fn the_drawing_set_has_a_fire_plan_a_zoned_storey() {
        use creabim_core::viewmodes::Purpose;
        let mut m = zoned(|_| "N01.01-I");
        let (tx, _) = crate::docset::drawing_set(&m).unwrap();
        tx.apply(&mut m).unwrap();
        let sheets: Vec<String> = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Sheet(s) if s.number.starts_with("E00_PBS_") => Some(s.number.clone()),
                _ => None,
            })
            .collect();
        assert!(!sheets.is_empty(), "{sheets:?}");
        assert_eq!(crate::docset::part_code(&sheets[0]), Some("E"));
        let fire: Vec<&creabim_core::View> = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::View(v) if Purpose::of(v) == Purpose::FireSafety => Some(v),
                _ => None,
            })
            .collect();
        assert!(!fire.is_empty());
        assert!(m
            .iter()
            .any(|e| matches!(&e.kind, ElementKind::View(v) if is_legend_view(v))));
        // the architect's plans stay the architect's
        assert!(m.iter().any(|e| matches!(&e.kind, ElementKind::View(v)
            if matches!(v.kind, creabim_core::ViewKind::Plan { .. })
                && Purpose::of(v) == Purpose::Architecture)));
        // and it is made once
        assert!(crate::docset::drawing_set(&m).is_none());
    }

    #[test]
    fn a_dash_dot_line_keeps_to_its_ends() {
        let mut items = vec![];
        let (a, b) = (DVec2::ZERO, DVec2::new(1.0, 0.0));
        dash_dot(&mut items, ElementId::NIL, a, b, 0.01);
        assert!(items.len() > 4);
        for i in &items {
            let PlanItem::Curve { points, .. } = i else {
                panic!()
            };
            assert!(points.iter().all(|p| p.x >= -1e-9 && p.x <= 1.0 + 1e-9));
        }
    }

    /// A window down to the floor with a lift-and-slide leaf is a way out
    /// to the open air as a door is; the same window turning and tilting
    /// is not (George 2026-12-18).
    #[test]
    fn a_lift_and_slide_door_is_an_exit_a_french_window_not() {
        use creabim_core::LeafOp;
        let mut m = zoned(|_| "N01.01-I");
        let level = first_level(&m);
        let before = routes(&m, level).exits.len();
        let walls: Vec<ElementId> = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Wall(w) if w.level == level => Some(e.id),
                _ => None,
            })
            .collect();
        let old = m
            .iter()
            .find(|e| {
                matches!(&e.kind, ElementKind::Opening(o)
                    if o.kind == OpeningKind::Window && walls.contains(&o.host))
            })
            .cloned()
            .expect("a window");
        let with = |op: LeafOp| {
            let mut now = old.clone();
            if let ElementKind::Opening(o) = &mut now.kind {
                o.height = 2.2;
                let floor = o.sill_from_floor(&m) - o.sill;
                o.sill = -floor;
                o.division = Some(creabim_core::joinery::FrameNode::leaf(op));
            }
            now
        };
        let mut french = m.clone();
        Transaction::new("french")
            .replace(old.clone(), with(LeafOp::TiltTurnLeft))
            .apply(&mut french)
            .unwrap();
        assert_eq!(routes(&french, level).exits.len(), before);
        Transaction::new("hs")
            .replace(old.clone(), with(LeafOp::LiftSlideLeft))
            .apply(&mut m)
            .unwrap();
        let r = routes(&m, level);
        assert_eq!(r.exits.len(), before + 1);
        assert!(r.exits.contains(&old.id));
    }

    /// The door of a room under 40 m² that no other route passes (a
    /// bathroom's) is where its route starts, not on it (vyhl. 94/2004
    /// § 65 ods. 5 b)); the exits are on it.
    #[test]
    fn a_dead_end_rooms_door_is_not_on_the_escape_route() {
        let m = zoned(|_| "N01.01-I");
        let level = first_level(&m);
        let r = routes(&m, level);
        assert!(!r.exits.is_empty());
        let on: Vec<ElementId> = r.doors.iter().map(|d| d.0).collect();
        assert!(r.exits.iter().all(|e| on.contains(e)));
        let spaces = spaces(&m, level);
        let doors = doors(&m, level, &spaces);
        let mut dead_ends = 0;
        for (i, s) in spaces.iter().enumerate() {
            let own: Vec<&Door> = doors
                .iter()
                .filter(|d| d.sides.contains(&Some(i)))
                .collect();
            let area = creabim_core::polygon::signed_area2(&s.outline).abs() / 2.0;
            if let [d] = own[..] {
                if d.sides.iter().all(|s| s.is_some()) && area < 40.0 {
                    dead_ends += 1;
                    assert!(!on.contains(&d.id), "{:?}", s.id);
                }
            }
        }
        assert!(dead_ends > 0);
    }

    /// Where a room's route starts (§ 65 ods. 5): under 40 m² at its
    /// door; up to 100 m² there only when c) 1. to 3. are shown; else at
    /// its farthest place.
    #[test]
    fn a_route_starts_at_the_door_of_a_small_room_only() {
        assert!(starts_at_door(39.9, 12.0, None, None));
        assert!(!starts_at_door(45.0, 9.0, Some(0.98), None));
        assert!(starts_at_door(45.0, 9.0, Some(0.98), Some(4.0)));
        assert!(!starts_at_door(45.0, 16.0, Some(0.98), Some(4.0)));
        assert!(!starts_at_door(45.0, 9.0, Some(1.2), Some(4.0)));
        assert!(!starts_at_door(101.0, 9.0, Some(0.98), Some(4.0)));
    }
}
