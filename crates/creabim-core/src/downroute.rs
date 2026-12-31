//! A downpipe's own way down (George 2026-12-21).
//!
//! By itself a downpipe turns once under its gutter to the facade and runs
//! straight down. Where a storey stands back or juts out that takes it
//! through the building, so, detached, it has offsets of its own at any
//! height, and may end on a terrace or a lower roof. [`through`] tells what
//! of the building it runs through, whichever way it goes.

use crate::flashing::{downpipe_outward, downpipe_place, gutter_of, Downpipe, FlashingItem};
use crate::polygon::contains;
use crate::{Element, ElementId, ElementKind, Model};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// Where a downpipe steps aside: two elbows and the piece between them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Offset {
    /// Its upper elbow, m above the gutter's level.
    pub z: f64,
    /// How far aside, in plan.
    pub by: DVec2,
    /// Its elbows' angle, degrees from upright.
    pub angle: f64,
}

/// How far over a terrace or lower roof [`landing`] ends a pipe, m; its
/// foot's height is then edited like any other.
const OVER: f64 = 0.05;

/// The height the offsets of `d` are measured from.
pub fn datum(model: &Model, d: &Downpipe) -> f64 {
    match model.get(d.gutter).map(|e| &e.kind) {
        Some(ElementKind::Flashing(f)) => crate::members::elevation(model, f.level),
        _ => 0.0,
    }
}

/// The height the neck under the outlet ends at.
pub fn neck(d: &Downpipe, top: f64, foot: f64) -> f64 {
    (top - d.size_mm / 1000.0).max(foot)
}

impl Offset {
    /// How much lower its lower elbow is.
    pub fn drop(&self) -> f64 {
        let a = self.angle.clamp(5.0, 90.0);
        if a > 89.9 {
            0.0
        } else {
            self.by.length() / a.to_radians().tan()
        }
    }
}

/// The two elbows of each offset, absolute, top down.
fn elbows(model: &Model, d: &Downpipe, route: &[Offset]) -> Vec<[DVec3; 2]> {
    let Some((at, top, foot)) = downpipe_place(model, d) else {
        return vec![];
    };
    let base = datum(model, d);
    let (mut p, mut z) = (at, neck(d, top, foot));
    route
        .iter()
        .map(|o| {
            // never up, nor under the foot
            let from = (base + o.z).min(z).max(foot);
            let to = (from - o.drop()).max(foot);
            let a = p.extend(from);
            p += o.by;
            z = to;
            [a, p.extend(to)]
        })
        .collect()
}

/// The axis of `d` going its own way, top down.
pub fn path(model: &Model, d: &Downpipe, route: &[Offset]) -> Vec<DVec3> {
    let Some((at, top, foot)) = downpipe_place(model, d) else {
        return vec![];
    };
    let mut out = vec![at.extend(top), at.extend(neck(d, top, foot))];
    for p in elbows(model, d, route).into_iter().flatten() {
        if out.last().is_none_or(|q| q.distance(p) > 1e-6) {
            out.push(p);
        }
    }
    let last = out.last().map_or(at, |p| p.truncate());
    out.push(last.extend(foot));
    out
}

/// The offsets that keep `d` exactly where it runs now.
pub fn kept(model: &Model, d: &Downpipe) -> Vec<Offset> {
    let path = crate::flashing::downpipe_path(model, d);
    let base = datum(model, d);
    match path[..] {
        [_, a, b, _] => vec![Offset {
            z: a.z - base,
            by: (b - a).truncate(),
            angle: d.elbow_angle.clamp(5.0, 85.0),
        }],
        _ => vec![],
    }
}

/// `d` given a way of its own, where it runs now. The elbows of its
/// offsets are counted from them, `elbows` keeps the others.
pub fn free(model: &Model, d: &mut Downpipe) {
    if d.route.is_none() {
        let route = kept(model, d);
        d.elbows = d.elbows.saturating_sub(2 * route.len() as u32);
        d.route = Some(route);
    }
}

/// `d` turned to the facade by the program again.
pub fn follow(model: &Model, d: &mut Downpipe) {
    if d.route.take().is_some() {
        d.elbows += 2 * kept(model, d).len() as u32;
        d.onto_roof = false;
    }
}

/// How many elbows of which angle `d` has.
pub fn elbow_counts(d: &Downpipe) -> Vec<(f64, usize)> {
    let mut out: Vec<(f64, usize)> = vec![];
    let own = d.route.iter().flatten().map(|o| (o.angle, 2));
    let others = [(d.elbow_angle, d.elbows as usize)];
    for (a, n) in own.chain(others).filter(|x| x.1 > 0) {
        match out.iter_mut().find(|x| (x.0 - a).abs() < 1e-6) {
            Some(x) => x.1 += n,
            None => out.push((a, n)),
        }
    }
    out
}

/// The offsets of a way of its own checked.
pub fn validate(route: &[Offset]) -> Result<(), String> {
    for o in route {
        if !(o.z.is_finite() && o.by.is_finite()) || !(5.0..=90.0).contains(&o.angle) {
            return Err("a downpipe's offset is out of range".into());
        }
    }
    Ok(())
}

/// Its grips: each offset's two elbows, then its foot.
pub fn grips(model: &Model, d: &Downpipe) -> Vec<DVec3> {
    let Some(route) = &d.route else {
        return vec![];
    };
    let mut out: Vec<DVec3> = elbows(model, d, route).into_iter().flatten().collect();
    out.extend(path(model, d, route).last());
    out
}

/// Grip `i` dragged by `by`: sideways the upright piece it is an end of
/// goes along, the rest stays; up and down the elbow alone.
pub fn drag(model: &Model, d: &mut Downpipe, i: usize, by: DVec3) {
    let ends = grips(model, d);
    let Some(route) = &mut d.route else { return };
    let n = route.len();
    // the upright piece: under offset `j - 1`, over offset `j`
    let j = i.div_ceil(2);
    let side = by.truncate();
    // the piece under the outlet hangs from it
    if j > 0 {
        route[j - 1].by += side;
        if let Some(next) = route.get_mut(j) {
            next.by -= side;
        }
    }
    if i == 2 * n {
        d.bottom += by.z;
    } else if by.z.abs() > 1e-9 {
        let o = &mut route[i / 2];
        if i % 2 == 0 {
            o.z += by.z;
        } else {
            // the lower elbow: the angle turns to it
            let fall = (ends[i - 1].z - ends[i].z - by.z).max(0.0);
            o.angle = o.by.length().atan2(fall).to_degrees().clamp(5.0, 90.0);
        }
    }
}

/// The heights a solid is between, at a point in plan.
type Heights<'a> = Box<dyn Fn(DVec2) -> (f64, f64) + 'a>;

/// One of the building's solids as a downpipe meets it.
struct Solid<'a> {
    id: ElementId,
    outline: Vec<DVec2>,
    holes: Vec<Vec<DVec2>>,
    /// Its underside and top at a point.
    span: Box<dyn Fn(DVec2) -> (f64, f64) + 'a>,
    /// A slab or a roof: water can run out on it.
    flat: bool,
}

impl Solid<'_> {
    /// Is some of a pipe of radius `r` round `p` inside it?
    fn meets(&self, p: DVec3, r: f64) -> bool {
        let at = p.truncate();
        let inside = |q: DVec2| {
            contains(&self.outline, q) && !self.holes.iter().any(|h| contains(h, q)) && {
                let (lo, hi) = (self.span)(q);
                p.z > lo + 0.01 && p.z < hi - 0.01
            }
        };
        inside(at)
            || (0..8).any(|k| {
                inside(at + DVec2::from_angle(f64::from(k) * std::f64::consts::FRAC_PI_4) * r)
            })
    }
}

/// The walls, slabs and roofs within `reach` of `near` in plan, but the
/// roof `d` drains: it runs under that one's eaves.
fn solids<'a>(model: &'a Model, d: &Downpipe, near: &[DVec3], reach: f64) -> Vec<Solid<'a>> {
    let own = gutter_of(model, d.gutter).and_then(|g| g.roof);
    let (lo, hi) = near.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(l, h), p| (l.min(p.truncate()), h.max(p.truncate())),
    );
    let by = |outline: &[DVec2]| {
        let (a, b) = outline.iter().fold(
            (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
            |(l, h), p| (l.min(*p), h.max(*p)),
        );
        a.cmple(hi + reach).all() && b.cmpge(lo - reach).all()
    };
    let mut out = vec![];
    for e in model.iter().filter(|e| Some(e.id) != own) {
        let (outline, span, flat): (_, Heights, _) = match &e.kind {
            ElementKind::Wall(w) if !w.is_arc() => {
                let z = crate::members::elevation(model, w.level) + w.base_offset;
                let n = w.direction().perp() * w.thickness / 2.0;
                let top = z + w.height;
                (
                    vec![w.start - n, w.end - n, w.end + n, w.start + n],
                    Box::new(move |_| (z, top)),
                    false,
                )
            }
            ElementKind::Slab(s) => {
                let z = crate::members::elevation(model, s.level);
                let t = s.thickness * s.slope_factor();
                (
                    s.outline(),
                    Box::new(move |p| {
                        let top = s.top_at(z, p);
                        (top - t, top)
                    }),
                    true,
                )
            }
            ElementKind::Roof(r) => (
                r.eave_outline(),
                Box::new(move |p| {
                    let under = r.base(model) + r.underside_at(p);
                    (under, under + r.vertical_thickness())
                }),
                true,
            ),
            _ => continue,
        };
        if !by(&outline) {
            continue;
        }
        out.push(Solid {
            id: e.id,
            holes: if flat {
                crate::slab::holes_of(model, e)
            } else {
                vec![]
            },
            outline,
            span,
            flat,
        });
    }
    out
}

/// Where a downpipe runs into something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub id: ElementId,
    pub at: DVec3,
    /// A slab or roof.
    pub flat: bool,
}

/// What of the building `d` runs through, top down, each once: walls,
/// slabs and roofs. An opening in a slab lets it through.
pub fn through(model: &Model, d: &Downpipe) -> Vec<Hit> {
    let path = crate::flashing::downpipe_path(model, d);
    let r = d.size_mm / 2000.0;
    let bodies = solids(model, d, &path, r);
    hits(&bodies, &path, r - 0.005)
}

fn hits(bodies: &[Solid], path: &[DVec3], r: f64) -> Vec<Hit> {
    let mut out: Vec<Hit> = vec![];
    if bodies.is_empty() {
        return out;
    }
    // under the neck: that is the gutter's own place at the eaves
    for w in path.windows(2).skip(1) {
        let n = (w[0].distance(w[1]) / 0.04).ceil().max(1.0) as usize;
        for k in 0..=n {
            let p = w[0].lerp(w[1], k as f64 / n as f64);
            for b in bodies {
                if out.iter().all(|h| h.id != b.id) && b.meets(p, r) {
                    out.push(Hit {
                        id: b.id,
                        at: p,
                        flat: b.flat,
                    });
                }
            }
        }
    }
    out
}

/// `d` ended on the terrace or lower roof it would run through.
pub fn landing(model: &Model, d: &Downpipe) -> Result<Downpipe, String> {
    let hit = through(model, d)
        .into_iter()
        .find(|h| h.flat)
        .ok_or("There is no terrace or roof under the downpipe")?;
    let top = crate::chimneycheck::roof_top_at(model, hit.id, hit.at.truncate())
        .ok_or("There is no terrace or roof under the downpipe")?;
    let mut out = d.clone();
    free(model, &mut out);
    out.bottom = top + OVER;
    // what stepped aside further down is left out
    let base = datum(model, d);
    if let Some(r) = &mut out.route {
        r.retain(|o| base + o.z > out.bottom + 1e-6);
    }
    out.onto_roof = true;
    Ok(out)
}

/// `d` led round the storeys that jut out, an offset over each.
pub fn round_building(model: &Model, d: &Downpipe) -> Result<Downpipe, String> {
    const REACH: f64 = 5.0;
    const NONE: &str = "No way round the building found: draw the offsets by hand";
    let away = downpipe_outward(model, d).ok_or(NONE)?;
    let mut out = d.clone();
    free(model, &mut out);
    out.onto_roof = false;
    let base = datum(model, d);
    let r = d.size_mm / 2000.0;
    let start = crate::flashing::downpipe_path(model, &out);
    let bodies = solids(model, d, &start, REACH + r);
    for _ in 0..20 {
        let way = crate::flashing::downpipe_path(model, &out);
        let found = hits(&bodies, &way, r - 0.005);
        let Some(hit) = found.first().copied() else {
            return Ok(out);
        };
        let foot = way.last().map_or(0.0, |p| p.z);
        // clear of all there is a metre down from it
        let blocked = |s: f64| {
            (0..=25).any(|k| {
                let z = (hit.at.z - 0.04 * f64::from(k)).max(foot);
                let p = (hit.at.truncate() + away * s).extend(z);
                bodies.iter().any(|b| b.meets(p, r + d.facade_gap - 0.001))
            })
        };
        let aside = (1..=(REACH / 0.01) as usize)
            .map(|k| k as f64 * 0.01)
            .find(|s| !blocked(*s))
            .ok_or(NONE)?;
        let mut o = Offset {
            z: 0.0,
            by: away * aside,
            angle: d.elbow_angle.clamp(5.0, 85.0),
        };
        // its slanted piece over what juts out, the pipe's side too
        let over = hit.at.z + o.drop() + r + 0.05;
        o.z = over - base;
        let last = out
            .route
            .as_ref()
            .and_then(|_| way.len().checked_sub(2))
            .map_or(f64::MAX, |k| way[k].z);
        if over > last + 1e-6 {
            return Err(NONE.into());
        }
        out.route.get_or_insert_default().push(o);
    }
    Err(NONE.into())
}

/// Every downpipe that runs through the building, and what it meets first.
pub fn astray(model: &Model) -> Vec<(ElementId, Vec<Hit>)> {
    model
        .iter()
        .filter_map(|e| Some((e.id, through(model, downpipe(e)?))))
        .filter(|(_, h)| !h.is_empty())
        .collect()
}

/// The downpipe `e` is, if it is one.
pub fn downpipe(e: &Element) -> Option<&Downpipe> {
    match &e.kind {
        ElementKind::Flashing(f) => match &f.item {
            FlashingItem::Downpipe(d) => Some(d),
            _ => None,
        },
        _ => None,
    }
}

/// Downpipes ending on a lower roof, other than those of gutter `but`:
/// where each lets its water out, and its gutter.
pub fn emptied<'a>(
    model: &'a Model,
    but: ElementId,
) -> impl Iterator<Item = (ElementId, ElementId, DVec3)> + 'a {
    model.iter().filter_map(move |e| {
        let d = downpipe(e).filter(|d| d.onto_roof && d.gutter != but)?;
        gutter_of(model, d.gutter)?;
        let foot = *crate::flashing::downpipe_path(model, d).last()?;
        Some((e.id, d.gutter, foot))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flashing::{downpipe_path, Flashing};
    use crate::{Document, Level, Roof, Slab, Transaction, Wall};

    const SHAPE: crate::RoofShape = crate::RoofShape::Hip;
    const STOREYS: usize = 10;

    /// Ten storeys 10 × 8 m, their south walls standing back by
    /// `back(storey)`, a flat slab on each, a roof with a gutter and a
    /// downpipe on the south.
    fn tower(back: impl Fn(usize) -> f64) -> (Document, ElementId) {
        let mut doc = Document::new();
        let mut tx = Transaction::new("tower");
        let mut level = None;
        for i in 0..STOREYS {
            let l = Element::new(
                format!("{}.NP", i + 1),
                ElementKind::Level(Level {
                    elevation: 3.0 * i as f64,
                    height: 3.0,
                }),
            );
            let id = l.id;
            tx = tx.insert(l);
            let y = back(i);
            let c = [
                DVec2::new(0.0, y),
                DVec2::new(10.0, y),
                DVec2::new(10.0, 8.0),
                DVec2::new(0.0, 8.0),
            ];
            let mut slab = Slab::new(id, c.to_vec(), 0.25);
            slab.top_offset = 3.0;
            tx = tx.insert(Element::new("Doska", ElementKind::Slab(slab)));
            for k in 0..4 {
                let w = Wall::new(id, c[k], c[(k + 1) % 4], 0.4, 2.75);
                tx = tx.insert(Element::new("Stena", ElementKind::Wall(w)));
            }
            level = Some((id, y));
        }
        let (level, y) = level.unwrap();
        let mut roof = Roof::new(
            level,
            vec![
                DVec2::new(0.0, y),
                DVec2::new(10.0, y),
                DVec2::new(10.0, 8.0),
                DVec2::new(0.0, 8.0),
            ],
            SHAPE,
        );
        roof.base_offset = 3.0;
        roof.overhang = 0.5;
        let roof = Element::new("Strecha", ElementKind::Roof(roof));
        let g = Element::new(
            "Žľab",
            ElementKind::Flashing(Flashing::gutter(
                level,
                Some(roof.id),
                vec![DVec2::new(-0.5, y - 0.5), DVec2::new(10.5, y - 0.5)],
            )),
        );
        let d = Element::new(
            "Zvod",
            ElementKind::Flashing(Flashing::downpipe(level, g.id, 2.0)),
        );
        let id = d.id;
        doc.commit(tx.insert(roof).insert(g).insert(d)).unwrap();
        (doc, id)
    }

    fn pipe(doc: &Document, id: ElementId) -> Downpipe {
        downpipe(doc.model().get(id).unwrap()).unwrap().clone()
    }

    fn set(doc: &mut Document, id: ElementId, d: Downpipe) {
        let before = doc.model().get(id).unwrap().clone();
        let mut after = before.clone();
        if let ElementKind::Flashing(f) = &mut after.kind {
            f.item = FlashingItem::Downpipe(d);
        }
        doc.commit(Transaction::new("set").replace(before, after))
            .unwrap();
    }

    #[test]
    fn a_plain_tower_lets_the_downpipe_by() {
        let (doc, id) = tower(|_| 0.0);
        assert_eq!(through(doc.model(), &pipe(&doc, id)), vec![]);
        assert!(landing(doc.model(), &pipe(&doc, id)).is_err());
    }

    #[test]
    fn a_storey_standing_back_takes_the_downpipe_through_those_under_it() {
        let (doc, id) = tower(|i| if i == STOREYS - 1 { 2.0 } else { 0.0 });
        let m = doc.model();
        let d = pipe(&doc, id);
        let hits = through(m, &d);
        // the terrace first, then the slab of every storey under it
        assert!(
            hits[0].flat && (hits[0].at.z - 27.0).abs() < 0.06,
            "{hits:?}"
        );
        assert_eq!(hits.iter().filter(|h| h.flat).count(), STOREYS - 1);
        assert_eq!(astray(m).len(), 1);
        // ended on the terrace it meets nothing
        let on = landing(m, &d).unwrap();
        assert!(on.onto_roof && (on.bottom - 27.05).abs() < 1e-9);
        assert_eq!(through(m, &on), vec![]);
        // or led over the terrace to the facade under it
        let round = round_building(m, &d).unwrap();
        assert_eq!(through(m, &round), vec![]);
        let path = downpipe_path(m, &round);
        assert!(path.windows(2).all(|w| w[1].z <= w[0].z + 1e-9), "{path:?}");
        let foot = path.last().unwrap();
        assert!((foot.y + 0.2 + 0.03 + 0.05).abs() < 0.02, "{foot}");
        assert_eq!(foot.z, 0.0);
    }

    #[test]
    fn a_ground_floor_jutting_out_is_gone_round() {
        let (doc, id) = tower(|i| if i == 0 { -1.0 } else { 0.0 });
        let m = doc.model();
        let d = pipe(&doc, id);
        assert!(!through(m, &d).is_empty());
        let round = round_building(m, &d).unwrap();
        assert_eq!(through(m, &round), vec![]);
        assert_eq!(round.route.as_ref().unwrap().len(), 2);
        assert!(downpipe_path(m, &round).last().unwrap().y < -1.2);
        assert!(through(m, &landing(m, &d).unwrap()).is_empty());
    }

    #[test]
    fn detached_it_stays_and_follows_the_facade_again() {
        let (mut doc, id) = tower(|_| 0.0);
        let was = pipe(&doc, id);
        let (path, rows) = (
            downpipe_path(doc.model(), &was),
            crate::flashing::rows(doc.model()),
        );
        let tx = crate::detach::detach(doc.model(), &[id]).unwrap();
        doc.commit(tx).unwrap();
        let own = downpipe_path(doc.model(), &pipe(&doc, id));
        assert!(path.iter().zip(&own).all(|(a, b)| a.distance(*b) < 1e-9));
        assert_eq!(path.len(), own.len());
        assert_eq!(crate::flashing::rows(doc.model()), rows);
        let tx = crate::detach::rejoin(doc.model(), &[id]).unwrap();
        doc.commit(tx).unwrap();
        assert_eq!(pipe(&doc, id), was);
    }

    #[test]
    fn grips_move_its_upright_pieces_and_elbows() {
        let (mut doc, id) = tower(|i| if i == 0 { -1.0 } else { 0.0 });
        let d = round_building(doc.model(), &pipe(&doc, id)).unwrap();
        set(&mut doc, id, d.clone());
        let m = doc.model();
        let before = grips(m, &d);
        assert_eq!(before.len(), 5);
        // the middle piece aside: its two ends go, the last piece stays
        let mut e = d.clone();
        drag(m, &mut e, 1, DVec3::new(0.3, 0.0, 0.0));
        let after = grips(m, &e);
        assert!((after[1].x - before[1].x - 0.3).abs() < 1e-9);
        assert!((after[2].x - before[2].x - 0.3).abs() < 1e-9);
        assert!((after[4].truncate() - before[4].truncate()).length() < 1e-9);
        // a lower elbow down turns the angle, the upper one stays
        let mut e = d.clone();
        drag(m, &mut e, 3, DVec3::new(0.0, 0.0, -0.2));
        let after = grips(m, &e);
        assert!((after[3].z - before[3].z + 0.2).abs() < 1e-9);
        assert!((after[2] - before[2]).length() < 1e-9);
        // the foot up
        let mut e = d;
        drag(m, &mut e, 4, DVec3::Z * 0.5);
        assert!((grips(m, &e)[4].z - 0.5).abs() < 1e-9);
    }

    #[test]
    fn what_runs_out_on_a_lower_roof_counts_in_its_gutter() {
        let (mut doc, id) = tower(|_| 0.0);
        let level = doc.model().levels().next().unwrap().0.id;
        let mut low = Roof::new(
            level,
            vec![
                DVec2::new(0.0, -4.0),
                DVec2::new(10.0, -4.0),
                DVec2::new(10.0, -0.2),
                DVec2::new(0.0, -0.2),
            ],
            SHAPE,
        );
        low.base_offset = 3.0;
        low.overhang = 0.3;
        let low = Element::new("Prístrešok", ElementKind::Roof(low));
        let g = Element::new(
            "Žľab 2",
            ElementKind::Flashing(Flashing::gutter(
                level,
                Some(low.id),
                vec![DVec2::new(-0.3, 0.1), DVec2::new(10.3, 0.1)],
            )),
        );
        let p = Element::new(
            "Zvod 2",
            ElementKind::Flashing(Flashing::downpipe(level, g.id, 5.0)),
        );
        let (gid, up) = (g.id, pipe(&doc, id).gutter);
        doc.commit(Transaction::new("low").insert(low).insert(g).insert(p))
            .unwrap();
        let of = |m: &Model, g| crate::flashing::catchment(m, g)[0].1;
        let (upper, alone) = (of(doc.model(), up), of(doc.model(), gid));
        assert!(upper > 1.0 && alone > 1.0);
        let d = landing(doc.model(), &pipe(&doc, id)).unwrap();
        set(&mut doc, id, d);
        assert!((of(doc.model(), gid) - alone - upper).abs() < 1e-9);
        assert_eq!(of(doc.model(), up), upper);
    }
}
