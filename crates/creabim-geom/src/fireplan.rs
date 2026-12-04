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

/// The zone boundary and code, magenta as in the sample.
pub const BOUNDARY: [f32; 3] = [0.85, 0.0, 0.85];
/// The fire resistance asked, green as in the sample.
pub const NEED: [f32; 3] = [0.0, 0.6, 0.0];
/// The escape routes, black.
pub const INK: [f32; 3] = [0.0, 0.0, 0.0];

/// Paper sizes, mm: the boundary's inset from the rooms' edges, its long
/// dash, gap and dot; the code's height; a tag's height and leader.
const INSET: f64 = 0.8;
const DASH: f64 = 8.0;
const GAP: f64 = 1.4;
const DOT: f64 = 0.3;
const CODE: f64 = 5.0;
const TAG: f64 = 2.5;
const LEADER: f64 = 6.0;

/// A room of the storey: its outline and its zone's code ("" none).
struct Space {
    id: ElementId,
    outline: Vec<DVec2>,
    zone: String,
    at: DVec2,
}

fn spaces(model: &Model, level: ElementId) -> Vec<Space> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Room(r) if r.level == level => {
                let s = creabim_core::room::shape(model, e.id)?;
                (s.outline.len() >= 3).then(|| Space {
                    id: e.id,
                    outline: s.outline,
                    zone: r.fire_zone.trim().to_string(),
                    at: r.at,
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

/// The walls of a storey as boxes, run on at their ends by half their
/// thickness to take in the corners they join at.
fn wall_boxes(model: &Model, level: ElementId) -> Vec<Vec<DVec2>> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) if w.level == level && w.start.distance(w.end) > 1e-6 => {
                let d = (w.end - w.start).normalize();
                let (n, t) = (d.perp() * w.thickness / 2.0, d * w.thickness / 2.0);
                let (a, b) = (w.start - t, w.end + t);
                Some(vec![a + n, b + n, b - n, a - n])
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
    walls: &[Vec<DVec2>],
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
        .any(|w| creabim_core::polygon::contains(w, end)))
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

/// The zones' boundaries on a storey: along each room's edges, inset a
/// little, where the room beyond is in another zone or there is none.
fn boundaries(items: &mut Vec<PlanItem>, spaces: &[Space], walls: &[Vec<DVec2>], mm: f64) {
    for (i, s) in spaces.iter().enumerate() {
        if s.zone.is_empty() {
            continue;
        }
        let o = &s.outline;
        let n = o.len();
        let ccw = creabim_core::polygon::signed_area2(o) > 0.0;
        let inset = creabim_core::members::offset_polygon(o, -INSET * mm);
        for k in 0..n {
            let (a, b) = (o[k], o[(k + 1) % n]);
            let len = a.distance(b);
            if len < 1e-6 {
                continue;
            }
            let dir = (b - a) / len;
            let out = if ccw { -dir.perp() } else { dir.perp() };
            let steps = (len / 0.2).ceil().max(1.0) as usize;
            let mut runs: Vec<(f64, f64)> = vec![];
            for st in 0..steps {
                let (t0, t1) = (st as f64 / steps as f64, (st + 1) as f64 / steps as f64);
                let p = a + (b - a) * ((t0 + t1) / 2.0);
                match zone_beyond(spaces, walls, i, p, out) {
                    Some(z) if z != s.zone => {}
                    _ => continue,
                }
                match runs.last_mut() {
                    Some(r) if (r.1 - t0).abs() < 1e-9 => r.1 = t1,
                    _ => runs.push((t0, t1)),
                }
            }
            let (ia, ib) = (inset[k], inset[(k + 1) % n]);
            for (t0, t1) in runs {
                dash_dot(items, s.id, ia + (ib - ia) * t0, ia + (ib - ia) * t1, mm);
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
    });
}

/// Each zone's code once on the storey, in its largest room, clear of
/// the room tags `tags` (where the view writes them).
fn codes(items: &mut Vec<PlanItem>, spaces: &[Space], tags: &[DVec2], mm: f64) {
    let mut largest: BTreeMap<&str, &Space> = BTreeMap::new();
    let area = |s: &Space| creabim_core::polygon::signed_area2(&s.outline).abs();
    for s in spaces.iter().filter(|s| !s.zone.is_empty()) {
        let e = largest.entry(&s.zone).or_insert(s);
        if area(s) > area(e) {
            *e = s;
        }
    }
    for (code, s) in largest {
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

/// The escape route's direction ("—<—"): a line `9` mm long through
/// `at` with a chevron pointing `dir`.
pub fn escape_arrow(items: &mut Vec<PlanItem>, id: ElementId, at: DVec2, dir: DVec2, mm: f64) {
    let d = dir.normalize_or_zero();
    let p = d.perp();
    let half = 4.5 * mm;
    items.push(PlanItem::Curve {
        id,
        points: vec![at - d * half, at + d * half],
        rgb: INK,
        dashed: false,
    });
    let tip = at + d * 1.0 * mm;
    let back = tip - d * 1.6 * mm;
    items.push(PlanItem::Curve {
        id,
        points: vec![back + p * 1.3 * mm, tip, back - p * 1.3 * mm],
        rgb: INK,
        dashed: false,
    });
}

/// The way out to the open air ("<— — —"): from `from` out along `dir`,
/// three dashes and the arrow's head at the far end.
pub fn exit_arrow(items: &mut Vec<PlanItem>, id: ElementId, from: DVec2, dir: DVec2, mm: f64) {
    let d = dir.normalize_or_zero();
    let p = d.perp();
    let (dash, gap) = (2.4 * mm, 1.2 * mm);
    let mut t = 0.0;
    for _ in 0..3 {
        items.push(PlanItem::Curve {
            id,
            points: vec![from + d * t, from + d * (t + dash)],
            rgb: INK,
            dashed: false,
        });
        t += dash + gap;
    }
    let tip = from + d * (t + 2.4 * mm);
    items.push(PlanItem::Curve {
        id,
        points: vec![from + d * t, tip],
        rgb: INK,
        dashed: false,
    });
    let back = tip - d * 2.2 * mm;
    items.push(PlanItem::Curve {
        id,
        points: vec![back + p * 1.4 * mm, tip, back - p * 1.4 * mm],
        rgb: INK,
        dashed: false,
    });
}

/// A door of the storey: where its middle is on the wall's axis, the
/// wall's normal and half thickness, and the rooms on its two sides.
struct Door {
    id: ElementId,
    mid: DVec2,
    n: DVec2,
    half: f64,
    sides: [Option<usize>; 2],
}

fn doors(model: &Model, level: ElementId, spaces: &[Space]) -> Vec<Door> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        if o.kind != OpeningKind::Door {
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
        out.push(Door {
            id: e.id,
            mid,
            n,
            half: w.thickness / 2.0,
            sides: [
                space_at(spaces, mid + n * off),
                space_at(spaces, mid - n * off),
            ],
        });
    }
    out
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
    let doors = doors(model, level, spaces);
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
        if fa == fb {
            continue;
        }
        // towards the side nearer the way out
        let dir = if fa > fb { -d.n } else { d.n };
        escape_arrow(items, d.id, d.mid, dir, mm);
    }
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
    codes(&mut out, &spaces, &tag_spots(model, view), mm);
    let grades = grades(model, &spaces);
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
        .map_or("N01.01-I".to_string(), |z| z.code.clone());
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
    escape_arrow(
        &mut items,
        view,
        DVec2::new(SAMPLE / 2.0, y),
        -DVec2::X,
        1.0,
    );
    y -= words(&mut items, y, "escape route, its direction") + 6.0;
    exit_arrow(
        &mut items,
        view,
        DVec2::new(SAMPLE - 2.0, y),
        -DVec2::X,
        1.0,
    );
    words(&mut items, y, "escape route, the exit to the open air");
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
        // the boundary: magenta dashes round the outside only
        let magenta = items
            .iter()
            .filter(|i| matches!(i, PlanItem::Curve { rgb, .. } if *rgb == BOUNDARY))
            .count();
        assert!(magenta > 10, "{magenta}");
        // the entrance leads out to the open air
        let black = items
            .iter()
            .filter(|i| matches!(i, PlanItem::Curve { rgb, .. } if *rgb == INK))
            .count();
        assert!(black >= 5, "{black}");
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
                .filter(|i| matches!(i, PlanItem::Curve { rgb, .. } if *rgb == BOUNDARY))
                .count()
        };
        assert_eq!(zones_on(&two, first_level(&two)), 2);
        // the wall between them is bounded on both sides now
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
}
