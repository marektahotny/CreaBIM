//! The reinforcement detail of a cast element on a reinforcement drawing
//! (výkres výstuže), the drawing's second stage (George 2026-12-09
//! "Začni etapu 2"), drawn as his sample "vystuzeZBprvkov.dxf" (sheet 02,
//! lintels and ring beams at 1:25):
//!
//! - a lintel: "PREKLAD P3 – 2 ks" and "DL. = 3,70 m" over its elevation
//!   (the concrete, the insulation under it, the opening's jambs, the
//!   bars and stirrups, the bearings' and the whole length's dimensions,
//!   its top's and underside's levels) and its section (the concrete,
//!   the insulation, the stirrup, the bars as dots with their marks'
//!   numbers); under them each bar drawn out at its length with its
//!   length over it and its number in a circle, "ØR12/4900 ks=2",
//!   "SPOLU = 2x2=4" and "(HORNÁ VÝSTUŽ PREKLADU)"; the stirrup drawn by
//!   its legs and hooks with its sizes;
//! - a ring beam: "VENIEC V1" and "DL. = 38,10 bm" over its section, the
//!   stirrup, and its running bars as a broken line "bm" with
//!   "ØR12 bm=200,00 (STYKOVAŤ S PRESAHOM 600 mm)".
//!
//! Lintels of one position (P3) with the same bars are one detail, their
//! pieces counted; a ring beam position (V1) is one detail of all its
//! beams. The bar marks are numbered for the whole project (George
//! 2026-12-08): the numbers given are kept in the project
//! ([`creabim_core::ProjectInfo::bar_numbers`]); a bar not numbered yet
//! takes the next number free, in the order the details lie on the
//! sheets.

use crate::annotation::TextLook;
use crate::paper::Anchor;
use crate::plan::{Pen, PlanItem, PlanView};
use creabim_core::rebar::{self, Bar, Role, Shape};
use creabim_core::structural;
use creabim_core::{ElementId, ElementKind, Model, ScheduleCategory, ViewKind};
use creabim_services::rcbars::{self, ElementBars};
use creabim_services::{rclintel, statics};
use glam::DVec2;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

type Marks = Result<Vec<ElementBars>, Vec<String>>;

/// The bar marks of the last model asked about, by its revision.
static CACHE: Mutex<Option<(u64, Arc<Marks>)>> = Mutex::new(None);

/// The details and the bar numbers of the last model asked about, by
/// its revision: a sheet draws each detail often.
static DETAILS: Mutex<Option<(u64, Arc<Vec<Detail>>)>> = Mutex::new(None);
type Numbers = BTreeMap<String, usize>;
static NUMBERS: Mutex<Option<(u64, Arc<Numbers>)>> = Mutex::new(None);

type Pinned = (Arc<Marks>, Arc<Vec<Detail>>);

thread_local! {
    /// Marks and details pinned while details are placed on copies of
    /// the model, so the statics are not worked out again for each copy.
    static PINNED: std::cell::RefCell<Option<Pinned>> = const { std::cell::RefCell::new(None) };
}

/// The value cached for revision `rev`, else `make`'s, kept.
fn cached<T>(cache: &Mutex<Option<(u64, Arc<T>)>>, rev: u64, make: impl FnOnce() -> T) -> Arc<T> {
    if let Ok(c) = cache.lock() {
        if let Some((r, v)) = &*c {
            if *r == rev {
                return v.clone();
            }
        }
    }
    let v = Arc::new(make());
    if let Ok(mut c) = cache.lock() {
        *c = Some((rev, v.clone()));
    }
    v
}

/// Every cast lintel's and ring beam's bar marks, worked out once a
/// revision of the model.
pub fn marks(model: &Model) -> Arc<Marks> {
    if let Some(m) = PINNED.with(|p| p.borrow().as_ref().map(|x| x.0.clone())) {
        return m;
    }
    cached(&CACHE, model.revision(), || {
        let s = crate::statics::settings(model);
        let tables = crate::statics::tables(model);
        marks_with(model, &s, &tables)
    })
}

/// [`marks`] by the settings `s` and the norm `tables`, not cached.
pub fn marks_with(
    model: &Model,
    s: &statics::Settings,
    tables: &[creabim_core::fireparams::ParamTable],
) -> Marks {
    let td = statics::take_down(model, s, tables);
    let checks = rclintel::check_all(model, &td, tables, s);
    let mut all = rcbars::element_bars(model, &checks, tables, s)?;
    // the RC beams between supports (prievlaky) as the frame designs
    // them (George 2026-12-11)
    if let Some(n) = &checks.norm {
        let cols = creabim_services::rccolumn::check_columns(model, &td, tables, s);
        all.extend(rcbars::frame_beam_bars(model, tables, &cols.beams, s));
        // and its columns (George 2026-12-11: "výstuž stĺpov … chýba
        // vo výkrese výstuže"); without their table rows none
        if let Ok(c) = rcbars::column_bars(model, n, tables, &cols.columns) {
            all.extend(c);
        }
        // the concrete stairs (George 2026-12-25)
        let stairs = creabim_services::rcstair::check_all(model, &td, tables, s);
        all.extend(creabim_services::rcstair::stair_bars(
            model, tables, &stairs, s,
        ));
    }
    Ok(all)
}

/// Runs `f` with the bar marks of `model` pinned, for work on copies of
/// it that change only views and sheets.
pub fn pinned<R>(model: &Model, f: impl FnOnce() -> R) -> R {
    let pin = (marks(model), details(model));
    PINNED.with(|p| *p.borrow_mut() = Some(pin));
    let r = f();
    PINNED.with(|p| *p.borrow_mut() = None);
    r
}

/// One detail: a lintel position's pieces with the same bars, or a ring
/// beam position.
#[derive(Clone, Debug, PartialEq)]
pub struct Detail {
    /// The elements it draws: the first is the one drawn.
    pub ids: Vec<ElementId>,
    /// "P3", "V1".
    pub mark: String,
    pub ring: bool,
    /// An RC beam between supports (prievlak), not a lintel.
    pub beam: bool,
    /// An RC column's: its foot, the footing under it, its bars' layout.
    pub column: Option<ColumnPart>,
    /// A concrete stair's: its flights as they are carried.
    pub stair: Option<crate::rebarstair::StairPart>,
    /// One piece's bars (a ring beam position's: all its beams', each
    /// mark once with its pieces or metres summed).
    pub bars: Vec<Bar>,
    /// Concrete length (a ring beam's: running length), m.
    pub length: f64,
    /// Concrete width and depth, m.
    pub width: f64,
    pub depth: f64,
    /// The insulation in the formwork outside and under it, m.
    pub outside: f64,
    pub under: f64,
    /// How far a lintel rests on the wall at each end, m.
    pub bearing: f64,
    /// The concrete's top above ±0,000, m.
    pub top: f64,
    /// How deep the ring beam is a lintel is merged with, m.
    pub ring_depth: Option<f64>,
    /// A ring beam's corner bars' φ and least mandrel, mm.
    pub mandrel: Option<(f64, f64)>,
}

/// What a column's detail draws besides a beam's: its foot above
/// ±0,000 (m), the footing it stands on (how far below the foot its top
/// is, its depth and width across it, m; none: 0) and its bars on each
/// face along b and h.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnPart {
    pub bottom: f64,
    pub gap: f64,
    pub footing: f64,
    pub footing_width: f64,
    pub along: (usize, usize),
    /// The starter bars' bend over the footing's underside, mm: the
    /// cover on blinding and the link's φ.
    pub starter_low: f64,
}

impl Detail {
    pub fn pieces(&self) -> usize {
        if self.ring {
            1
        } else {
            self.ids.len()
        }
    }

    /// The cover to the stirrups, mm, from the outer stirrup's width.
    pub fn cover(&self) -> Option<f64> {
        if let Some(s) = &self.stair {
            return Some(s.cover);
        }
        self.bars
            .iter()
            .filter(|b| b.role == Role::Stirrups)
            .find_map(|s| match s.shape {
                Shape::Stirrup { width, .. } => Some((self.width * 1000.0 - width) / 2.0),
                _ => None,
            })
            .map(|c| c.round())
    }

    /// "PREKLAD P3", "VENIEC V1".
    pub fn title(&self) -> String {
        let word = if self.stair.is_some() {
            "SCHODISKO"
        } else if self.ring {
            "VENIEC"
        } else if self.column.is_some() {
            "STĹP"
        } else if self.beam {
            "PRIEVLAK"
        } else {
            "PREKLAD"
        };
        format!("{word} {}", self.mark)
    }

    /// The element's word after a bar's role: "PREKLADU", "VENCA".
    fn word(&self) -> &'static str {
        if self.stair.is_some() {
            "SCHODISKA"
        } else if self.ring {
            "VENCA"
        } else if self.column.is_some() {
            "STĹPA"
        } else if self.beam {
            "PRIEVLAKU"
        } else {
            "PREKLADU"
        }
    }
}

fn beam(model: &Model, id: ElementId) -> Option<&creabim_core::Beam> {
    match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Beam(b)) => Some(b),
        _ => None,
    }
}

/// The insulation in a beam's formwork outside and under it, m.
fn insulation(model: &Model, id: ElementId) -> (f64, f64) {
    let Some(e) = model.get(id) else {
        return (0.0, 0.0);
    };
    let Some(b) = beam(model, id) else {
        return (0.0, 0.0);
    };
    let Some(w) = &b.wrap else {
        return (0.0, 0.0);
    };
    let ext = creabim_core::wrap::exterior_side(model, e).unwrap_or(0);
    let under = if b.lintel.is_some() { w.sides[2] } else { 0.0 };
    (w.sides[ext], under)
}

/// Bars of several elements as one list: the same mark (key and role)
/// once, its pieces summed; runs by their metres.
fn merged(all: &[&[Bar]]) -> Vec<Bar> {
    let mut out: Vec<Bar> = vec![];
    for bars in all {
        for b in *bars {
            match out
                .iter_mut()
                .find(|o| o.key() == b.key() && (o.role == b.role || is_run(o)))
            {
                Some(o) => match (&mut o.shape, b.shape) {
                    (Shape::Run { metres, .. }, Shape::Run { metres: m, .. }) => {
                        *metres += m * b.count as f64 / o.count.max(1) as f64;
                    }
                    _ => o.count += b.count,
                },
                None => out.push(b.clone()),
            }
        }
    }
    for o in &mut out {
        if let Shape::Run { metres, .. } = &mut o.shape {
            *metres = (*metres * 100.0).round() / 100.0;
        }
    }
    out
}

/// A ring beam position's bars: its stirrups summed over its beams, its
/// tie bars run round the whole position (all its beams, `length` m) in
/// stock bars, lapped, as one mark a diameter (the sample's "ØR12,
/// bm=200,00"): as many side by side as a beam has. A diameter only some
/// of the beams have, or in another number, runs along those only.
/// `beams`: each with its own length, m.
fn ring_bars(beams: &[(&ElementBars, f64)], length: f64) -> Vec<Bar> {
    let lengths: Vec<f64> = beams.iter().map(|b| b.1).collect();
    let beams: Vec<&ElementBars> = beams.iter().map(|b| b.0).collect();
    let lists: Vec<&[Bar]> = beams.iter().map(|b| b.bars.as_slice()).collect();
    let mut out: Vec<Bar> = merged(&lists).into_iter().filter(|b| !is_run(b)).collect();
    let mut phis: Vec<f64> = vec![];
    for b in beams
        .iter()
        .flat_map(|b| b.bars.iter())
        .filter(|b| is_run(b))
    {
        if !phis.contains(&b.phi) {
            phis.push(b.phi);
        }
    }
    for phi in phis {
        let counts: Vec<usize> = beams
            .iter()
            .map(|e| {
                e.bars
                    .iter()
                    .filter(|b| is_run(b) && b.phi == phi)
                    .map(|b| b.count)
                    .sum::<usize>()
            })
            .collect();
        let n = counts.iter().copied().max().unwrap_or(0);
        let length = if counts.iter().all(|c| *c == n) {
            length
        } else {
            let along: f64 = counts
                .iter()
                .zip(&lengths)
                .map(|(c, l)| *c as f64 * l)
                .sum();
            along / n.max(1) as f64
        };
        let lap = beams
            .iter()
            .flat_map(|e| e.laps.iter())
            .filter(|l| l.0 == phi)
            .map(|l| l.1)
            .fold(0.0, f64::max);
        let role = beams
            .iter()
            .flat_map(|e| e.bars.iter())
            .find(|b| is_run(b) && b.phi == phi)
            .map_or(Role::Bottom, |b| b.role);
        out.push(creabim_core::rebar::run_bars(
            role,
            n,
            phi,
            length,
            lap,
            rcbars::STOCK_M,
        ));
    }
    out
}

fn is_run(b: &Bar) -> bool {
    matches!(b.shape, Shape::Run { .. })
}

/// Every detail the model's cast lintels and ring beams make, lintels by
/// position first; worked out once a revision.
pub fn details(model: &Model) -> Arc<Vec<Detail>> {
    if let Some(d) = PINNED.with(|p| p.borrow().as_ref().map(|x| x.1.clone())) {
        return d;
    }
    cached(&DETAILS, model.revision(), || make_details(model))
}

fn make_details(model: &Model) -> Vec<Detail> {
    let m = marks(model);
    let Ok(all) = &*m else {
        return vec![];
    };
    let bars_of = |id: ElementId| all.iter().find(|x| x.id == id).map(|x| &x.bars);
    let mut out: Vec<Detail> = vec![];
    for p in structural::lintel_positions(model) {
        let mut here: Vec<Detail> = vec![];
        for g in &p.groups {
            for id in g {
                let (Some(b), Some(bars)) = (beam(model, *id), bars_of(*id)) else {
                    continue;
                };
                // an RC beam between supports (prievlak): no bearing, the
                // boards round it the façade's, not its formwork's
                let rc_beam = model
                    .get(*id)
                    .is_some_and(|e| structural::is_rc_beam(model, e));
                let bearing = match b.lintel.as_ref().and_then(|l| l.cast) {
                    Some(cast) => cast.bearing,
                    None if rc_beam => 0.0,
                    None => continue,
                };
                if let Some(d) = here.iter_mut().find(|d| &d.bars == bars) {
                    d.ids.push(*id);
                    continue;
                }
                let (outside, under) = if rc_beam {
                    (0.0, 0.0)
                } else {
                    insulation(model, *id)
                };
                here.push(Detail {
                    ids: vec![*id],
                    mark: p.mark.clone(),
                    ring: false,
                    beam: rc_beam,
                    column: None,
                    stair: None,
                    bars: bars.clone(),
                    length: b.length(),
                    width: b.width,
                    depth: b.depth,
                    outside,
                    under,
                    bearing,
                    top: b.top(model),
                    ring_depth: b
                        .lintel
                        .as_ref()
                        .and_then(|_| creabim_core::masonry::joined_ring_depth(model, b)),
                    mandrel: None,
                });
            }
        }
        out.extend(here);
    }
    for p in structural::ring_positions(model) {
        let mine: Vec<(&ElementBars, f64)> = p
            .beams
            .iter()
            .filter_map(|id| {
                let len = beam(model, *id)?.length();
                Some((all.iter().find(|x| x.id == *id)?, len))
            })
            .collect();
        // the bars typed for the whole position, as they are
        let whole = p
            .beams
            .iter()
            .filter_map(|id| beam(model, *id)?.rebar.as_ref())
            .find(|r| r.whole);
        let Some(b) = p.beams.first().and_then(|id| beam(model, *id)) else {
            continue;
        };
        if mine.is_empty() {
            continue;
        }
        let (outside, under) = insulation(model, p.beams[0]);
        out.push(Detail {
            ids: p.beams.clone(),
            mark: p.mark.clone(),
            ring: true,
            beam: false,
            column: None,
            stair: None,
            bars: match whole {
                Some(r) => r.bars.clone(),
                None => ring_bars(&mine, p.length),
            },
            length: p.length,
            width: p.width,
            depth: p.depth,
            outside,
            under,
            bearing: 0.0,
            top: b.top(model),
            ring_depth: None,
            mandrel: mine.iter().filter_map(|(e, _)| e.mandrel).reduce(|a, b| {
                if b.1 > a.1 {
                    b
                } else {
                    a
                }
            }),
        });
    }
    // the RC columns by position, those with the same bars one detail
    let ground = creabim_services::statics::value(
        &crate::statics::tables(model),
        "stat_concrete_column",
        "ground_cover",
        "value",
    )
    .unwrap_or(0.0);
    for p in structural::column_positions(model) {
        let mut here: Vec<Detail> = vec![];
        for id in &p.columns {
            let Some(x) = all.iter().find(|x| x.id == *id) else {
                continue;
            };
            let Some(ElementKind::Column(c)) = model.get(*id).map(|e| &e.kind) else {
                continue;
            };
            if let Some(d) = here.iter_mut().find(|d| d.bars == x.bars) {
                d.ids.push(*id);
                continue;
            }
            let creabim_core::members::Profile::Rectangle { width, depth } = c.profile else {
                continue;
            };
            let (z0, z1) = c.span(model);
            let (gap, footing, footing_width) = rcbars::footing_under(model, c)
                .map_or((0.0, 0.0, 0.0), |f| (f.gap, f.depth, f.width));
            here.push(Detail {
                ids: vec![*id],
                mark: p.mark.clone(),
                ring: false,
                beam: false,
                column: Some(ColumnPart {
                    bottom: z0,
                    gap,
                    footing,
                    footing_width,
                    along: x.along.unwrap_or((2, 2)),
                    starter_low: ground
                        + x.bars
                            .iter()
                            .find(|b| b.role == Role::Stirrups)
                            .map_or(0.0, |b| b.phi),
                }),
                stair: None,
                bars: x.bars.clone(),
                length: z1 - z0,
                width,
                depth,
                outside: 0.0,
                under: 0.0,
                bearing: 0.0,
                top: z1,
                ring_depth: None,
                mandrel: None,
            });
        }
        out.extend(here);
    }
    // the concrete stairs, each its own detail
    for (id, mark) in structural::stair_positions(model) {
        let (Some(x), Some(ElementKind::Stair(s))) = (
            all.iter().find(|x| x.id == id),
            model.get(id).map(|e| &e.kind),
        ) else {
            continue;
        };
        let Ok(strips) = creabim_services::rcstair::strips(model, s) else {
            continue;
        };
        if x.bars.is_empty() {
            continue;
        }
        out.push(Detail {
            ids: vec![id],
            mark,
            ring: false,
            beam: false,
            column: None,
            stair: Some(crate::rebarstair::StairPart {
                strips,
                cover: x.cover.unwrap_or(25.0),
            }),
            bars: x.bars.clone(),
            length: s.rise(model),
            width: s.width,
            depth: s.waist,
            outside: 0.0,
            under: 0.0,
            bearing: 0.0,
            top: s.base(model) + s.rise(model),
            ring_depth: None,
            mandrel: None,
        });
    }
    out
}

/// The detail element `id` is drawn in.
pub fn detail_of(model: &Model, id: ElementId) -> Option<Detail> {
    details(model).iter().find(|d| d.ids.contains(&id)).cloned()
}

/// The reinforcement details placed on sheets, as (sheet number,
/// viewport's centre, view, element), in the order of the sheets and, on
/// each, top to bottom and left to right.
pub fn placed(model: &Model) -> Vec<(ElementId, ElementId)> {
    let mut out: Vec<(String, f64, f64, ElementId, ElementId)> = vec![];
    for e in model.iter() {
        let ElementKind::Viewport(vp) = &e.kind else {
            continue;
        };
        let Some(ElementKind::View(v)) = model.get(vp.view).map(|x| &x.kind) else {
            continue;
        };
        let (true, Some(id)) = (is_detail(v), v.detail_of) else {
            continue;
        };
        let number = match model.get(vp.sheet).map(|s| &s.kind) {
            Some(ElementKind::Sheet(s)) => s.number.clone(),
            _ => continue,
        };
        out.push((number, -vp.center.y, vp.center.x, vp.view, id));
    }
    out.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then(a.2.total_cmp(&b.2))
    });
    out.into_iter().map(|x| (x.3, x.4)).collect()
}

/// Is `v` a reinforcement detail?
pub fn is_detail(v: &creabim_core::View) -> bool {
    matches!(
        v.kind,
        ViewKind::Schedule {
            category: ScheduleCategory::RebarDetail,
            ..
        }
    )
}

/// The bars' keys in the order they are numbered: the placed details',
/// then the others'.
fn order(model: &Model, ds: &[Detail]) -> Vec<String> {
    let mut keys: Vec<String> = vec![];
    let mut push = |d: &Detail| {
        for b in rows(d) {
            let k = b.key();
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    };
    let mut done: Vec<usize> = vec![];
    for (_, id) in placed(model) {
        if let Some(i) = ds.iter().position(|d| d.ids.contains(&id)) {
            if !done.contains(&i) {
                done.push(i);
                push(&ds[i]);
            }
        }
    }
    for (i, d) in ds.iter().enumerate() {
        if !done.contains(&i) {
            push(d);
        }
    }
    keys
}

/// The project's numbers of the bar marks: those kept in the project,
/// then the next free ones for bars not numbered yet.
pub fn numbers(model: &Model) -> Arc<BTreeMap<String, usize>> {
    cached(&NUMBERS, model.revision(), || make_numbers(model))
}

fn make_numbers(model: &Model) -> BTreeMap<String, usize> {
    let kept = model
        .project_info()
        .map(|(_, p)| p.bar_numbers.clone())
        .unwrap_or_default();
    let mut out: BTreeMap<String, usize> = kept
        .iter()
        .enumerate()
        .map(|(i, k)| (k.clone(), i + 1))
        .collect();
    let mut next = kept.len() + 1;
    for k in order(model, &details(model)) {
        out.entry(k).or_insert_with(|| {
            next += 1;
            next - 1
        });
    }
    out
}

/// Keeps the numbers the bars have now in the project: the ones not
/// numbered yet take the next free ones. None when all are kept.
pub fn keep_numbers(model: &Model) -> Option<creabim_core::Transaction> {
    let (pid, info) = model.project_info()?;
    let mut keys = info.bar_numbers.clone();
    let before = keys.len();
    for k in order(model, &details(model)) {
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    (keys.len() > before).then(|| with_numbers(model, pid, keys, "Number the bar marks"))?
}

/// Numbers the bar marks afresh from 1, in the order the details lie on
/// the sheets (top to bottom, left to right), the ones not placed after.
pub fn renumber(model: &Model) -> Option<creabim_core::Transaction> {
    let (pid, _) = model.project_info()?;
    let keys = order(model, &details(model));
    with_numbers(model, pid, keys, "Renumber the bar marks")
}

fn with_numbers(
    model: &Model,
    pid: ElementId,
    keys: Vec<String>,
    label: &str,
) -> Option<creabim_core::Transaction> {
    let before = model.get(pid)?.clone();
    let mut after = before.clone();
    let ElementKind::Project(p) = &mut after.kind else {
        return None;
    };
    if p.bar_numbers == keys {
        return None;
    }
    p.bar_numbers = keys;
    Some(creabim_core::Transaction::new(label).replace(before, after))
}

/// The heights of `n` skin bars on a side face: evenly between the bars
/// at the bottom and the middle of the depth (STN EN 1992-1-1 7.3.3(3):
/// between the tension steel and the neutral axis).
fn side_levels(n: usize, bot: f64, top: f64, inset: f64) -> Vec<f64> {
    let lo = bot + inset;
    let hi = (bot + top) / 2.0;
    (1..=n)
        .map(|i| lo + (hi - lo) * i as f64 / (n + 1) as f64)
        .collect()
}

/// The heights of the side bars `bar` of detail `d`: skin bars up the
/// lower half; those longer than a lintel merged with a ring beam are the
/// ring beam's own running through it, so they lie within its depth, from
/// its lower bars up (as the engineer draws them, RD Baláž).
fn distribution_levels(d: &Detail, bar: &Bar, bot: f64, top: f64, inset: f64, k: f64) -> Vec<f64> {
    let n = bar.count / 2;
    match d.ring_depth {
        Some(ring) if bar.length() > d.length * 1000.0 && n > 0 => {
            let lo = top - ring * 1000.0 * k + inset;
            let hi = top - inset;
            (0..n)
                .map(|i| lo + (hi - lo) * i as f64 / n as f64)
                .collect()
        }
        _ => side_levels(n, bot, top, inset),
    }
}

/// The detail's bars in the order they are written: the stirrups, then
/// the runs or straight bars from the top down (as the sample).
pub fn rows(d: &Detail) -> Vec<&Bar> {
    let rank = |b: &Bar| match b.role {
        Role::Stirrups => 0,
        Role::Top => 1,
        Role::Distribution | Role::Horizontal | Role::Corner => 2,
        Role::Vertical | Role::Starters => 3,
        Role::Bottom => 4,
    };
    let mut v: Vec<&Bar> = d.bars.iter().collect();
    v.sort_by_key(|b| rank(b));
    v
}

/// The views of the details placed of element `id`.
pub fn views_of(model: &Model, id: ElementId) -> Vec<ElementId> {
    let ids = detail_of(model, id).map_or(vec![id], |d| d.ids);
    model
        .iter()
        .filter(|e| match &e.kind {
            ElementKind::View(v) => is_detail(v) && v.detail_of.is_some_and(|x| ids.contains(&x)),
            _ => false,
        })
        .map(|e| e.id)
        .collect()
}

/// A new detail view of the detail `d`, at 1:25 (the sample's scale),
/// its title its own (the view's sheet title hidden).
pub fn new_view(d: &Detail) -> creabim_core::Element {
    let mut v = creabim_core::View::schedule(ScheduleCategory::RebarDetail);
    v.scale = DETAIL_SCALE;
    v.detail_of = d.ids.first().copied();
    v.sheet_title.hidden = true;
    creabim_core::Element::new(d.title(), ElementKind::View(v))
}

/// The sample's scale.
pub const DETAIL_SCALE: f64 = 25.0;

/// Places the details of `ids` (each one not placed yet) on `sheet`, each
/// in the next free spot, and keeps their bars' numbers; the details the
/// sheet has no room for come back (for the next sheet). None when there
/// is nothing to place.
pub fn place(
    model: &Model,
    sheet: ElementId,
    ids: &[ElementId],
) -> Option<(creabim_core::Transaction, Vec<ElementId>)> {
    pinned(model, || {
        let mut work = model.clone();
        let mut tx = creabim_core::Transaction::new("Place reinforcement details");
        let ds = details(model);
        let mut done: Vec<usize> = vec![];
        // first every view, its viewport off the sheet, so that the list
        // already has its rows when it takes its corner
        let away = DVec2::splat(-1.0e5);
        // (the new view, or None for one there was, its viewport, the
        // detail's first element)
        let mut vps: Vec<(
            Option<creabim_core::Element>,
            creabim_core::Element,
            ElementId,
        )> = vec![];
        let on_sheet = |m: &Model, view: ElementId| {
            m.iter()
                .any(|e| matches!(&e.kind, ElementKind::Viewport(vp) if vp.view == view))
        };
        for id in ids {
            let Some(i) = ds.iter().position(|d| d.ids.contains(id)) else {
                continue;
            };
            let there = views_of(&work, *id);
            if done.contains(&i) || there.iter().any(|v| on_sheet(&work, *v)) {
                continue;
            }
            done.push(i);
            // a view of it placed nowhere (its drawing deleted) goes on
            // the sheet again rather than a second one being made
            let (view, vid) = match there.first() {
                Some(v) => (None, *v),
                None => {
                    let view = new_view(&ds[i]);
                    let vid = view.id;
                    let one = creabim_core::Transaction::new("view").insert(view.clone());
                    if one.apply(&mut work).is_err() {
                        continue;
                    }
                    (Some(view), vid)
                }
            };
            let vp = crate::sheet::new_viewport(&work, sheet, vid, away);
            let vpe = creabim_core::Element::new("Viewport", ElementKind::Viewport(vp));
            let two = creabim_core::Transaction::new("viewport").insert(vpe.clone());
            if two.apply(&mut work).is_err() {
                continue;
            }
            vps.push((view, vpe, ds[i].ids[0]));
        }
        if vps.is_empty() {
            return None;
        }
        // the sheet's list of reinforcement, once per sheet, in the top
        // right corner where that is free
        if !has_list(&work, sheet) {
            // a list placed nowhere (left by a deleted drawing) is taken
            // rather than a second one made (George 2026-12-12)
            let spare = work.iter().find(|e| {
                matches!(&e.kind, ElementKind::View(v) if matches!(v.kind,
                    ViewKind::Schedule { category: ScheduleCategory::RebarList, .. }))
                    && !on_sheet(&work, e.id)
            });
            let (view, made) = match spare {
                Some(e) => (e.clone(), false),
                None => {
                    let mut v = creabim_core::View::schedule(ScheduleCategory::RebarList);
                    v.sheet_title.hidden = true;
                    let view = creabim_core::Element::new(
                        creabim_core::words::tr("List of reinforcement"),
                        ElementKind::View(v),
                    );
                    (view, true)
                }
            };
            let vid = view.id;
            let one = if made {
                creabim_core::Transaction::new("view").insert(view.clone())
            } else {
                creabim_core::Transaction::new("view")
            };
            if one.apply(&mut work).is_ok() {
                let at = crate::sheet::top_right_spot(&work, sheet, vid)
                    .unwrap_or_else(|| crate::sheet::free_spot(&work, sheet, vid));
                let vp = crate::sheet::new_viewport(&work, sheet, vid, at);
                let vpe = creabim_core::Element::new("Viewport", ElementKind::Viewport(vp));
                let two = creabim_core::Transaction::new("viewport").insert(vpe.clone());
                if two.apply(&mut work).is_ok() {
                    if made {
                        tx = tx.insert(view);
                    }
                    tx = tx.insert(vpe);
                }
            }
        }
        // then each detail in the next free spot; on a sheet already
        // without any, the first in its middle whatever its size
        let mut empty = !model.iter().any(|e| match &e.kind {
            ElementKind::Viewport(vp) if vp.sheet == sheet => {
                matches!(model.get(vp.view).map(|x| &x.kind), Some(ElementKind::View(v)) if is_detail(v))
            }
            _ => false,
        });
        let mut left = vec![];
        let mut any = false;
        for (view, vpe, first) in vps {
            let ElementKind::Viewport(mut vp) = vpe.kind.clone() else {
                continue;
            };
            // still away, it covers nothing on the sheet
            let spot = crate::sheet::free_spot_in(&work, sheet, vp.view)
                .or_else(|| empty.then(|| crate::sheet::free_spot(&work, sheet, vp.view)));
            let Some(at) = spot else {
                // no room: off this sheet again, for the next one
                // (a view there was stays, only its viewport goes)
                let off = match &view {
                    Some(v) => creabim_core::Transaction::new("off").remove_cascade(&work, v.id),
                    None => creabim_core::Transaction::new("off").remove_cascade(&work, vpe.id),
                };
                let _ = off.apply(&mut work);
                left.push(first);
                continue;
            };
            vp.center = at;
            let mut placed = vpe.clone();
            placed.kind = ElementKind::Viewport(vp);
            let back = creabim_core::Transaction::new("viewport").replace(vpe, placed.clone());
            if back.apply(&mut work).is_err() {
                continue;
            }
            if let Some(view) = view {
                tx = tx.insert(view);
            }
            tx = tx.insert(placed);
            empty = false;
            any = true;
        }
        if !any {
            // nothing fits: the sheet stays as it was
            return Some((
                creabim_core::Transaction::new("Place reinforcement details"),
                left,
            ));
        }
        if let Some(n) = keep_numbers(&work) {
            for op in n.ops {
                tx.ops.push(op);
            }
        }
        Some((tx, left))
    })
}

/// Whether `sheet` already shows a list of reinforcement.
pub fn has_list(model: &Model, sheet: ElementId) -> bool {
    model.iter().any(|e| match &e.kind {
        ElementKind::Viewport(vp) if vp.sheet == sheet => matches!(
            model.get(vp.view).map(|x| &x.kind),
            Some(ElementKind::View(v)) if matches!(
                v.kind,
                ViewKind::Schedule {
                    category: ScheduleCategory::RebarList,
                    ..
                }
            )
        ),
        _ => false,
    })
}

/// The details' bar marks as a table (for the exports): each detail's
/// marks with their numbers, bars and pieces.
pub fn schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row, Schedule};
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let nums = numbers(model);
    let mut out = vec![];
    for d in details(model).iter() {
        // a stair's bars of one mark lie in several places: once here
        let one = merged(&[&d.bars]);
        let one = Detail {
            bars: if d.stair.is_some() {
                one
            } else {
                d.bars.clone()
            },
            ..d.clone()
        };
        for b in rows(&one) {
            out.push(Row {
                id: d.ids[0],
                cells: vec![
                    d.title(),
                    nums.get(&b.key()).map_or(String::new(), |n| n.to_string()),
                    b.text(),
                    d.pieces().to_string(),
                    format!("{} {}", b.role.words(), d.word()),
                ],
                group: false,
            });
        }
    }
    Schedule {
        category: ScheduleCategory::RebarDetail,
        columns: vec![
            col("Element", 30.0, false),
            col("Mark", 14.0, true),
            col("Bar", 60.0, false),
            col("Pieces", 14.0, true),
            col("Role", 60.0, false),
        ],
        listed: out.len(),
        rows: out,
        totals: vec![],
        above_totals: vec![],
    }
}

// ---- drawing ----

/// Letter heights, paper mm: the title, its length, the bars' texts.
pub(crate) const TITLE: f64 = 5.0;
pub(crate) const SUB: f64 = 3.0;
pub(crate) const TEXT: f64 = 2.5;
/// A mark's number's circle, radius, mm.
pub(crate) const BUBBLE: f64 = 3.2;
/// The bars' line, mm wide.
const BAR_W: f64 = 0.35;
const INK: [f32; 3] = [0.0, 0.0, 0.0];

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

    pub(crate) fn rect(&mut self, lo: DVec2, hi: DVec2, pen: Pen) {
        let c = [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)];
        for i in 0..4 {
            self.line(c[i], c[(i + 1) % 4], pen);
        }
    }

    pub(crate) fn bar(&mut self, pts: Vec<DVec2>) {
        self.items.push(PlanItem::Curve {
            id: self.id,
            points: pts,
            rgb: INK,
            dashed: false,
            width: BAR_W,
        });
    }

    pub(crate) fn dot(&mut self, c: DVec2, r: f64) {
        let pts = (0..12)
            .map(|i| c + DVec2::from_angle(i as f64 * std::f64::consts::TAU / 12.0) * r)
            .collect();
        self.items.push(PlanItem::Fill {
            id: self.id,
            points: pts,
            hatch: creabim_core::Hatch::Solid,
            rgb: Some(INK),
        });
    }

    pub(crate) fn circle(&mut self, c: DVec2, r: f64) {
        self.items.push(PlanItem::Arc {
            id: self.id,
            pen: Pen::Fine,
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

    /// Text reading upwards, centred on `at`.
    pub(crate) fn vtext(&mut self, at: DVec2, text: &str, size: f64) {
        self.items.push(PlanItem::Annotation {
            id: self.id,
            item: Box::new(crate::annotation::Annotation {
                shape: crate::annotation::Shape::Along {
                    at,
                    angle: std::f64::consts::FRAC_PI_2,
                },
                text: text.to_string(),
                look: TextLook {
                    size,
                    ..TextLook::default()
                },
                mm: 1.0,
            }),
        });
    }

    /// Text along `angle` (radians), centred on `at`.
    pub(crate) fn atext(&mut self, at: DVec2, angle: f64, text: &str, size: f64) {
        self.items.push(PlanItem::Annotation {
            id: self.id,
            item: Box::new(crate::annotation::Annotation {
                shape: crate::annotation::Shape::Along { at, angle },
                text: text.to_string(),
                look: TextLook {
                    size,
                    ..TextLook::default()
                },
                mm: 1.0,
            }),
        });
    }

    /// A dimension from `a` to `b`, its line `offset` to their left.
    pub(crate) fn dim(&mut self, a: DVec2, b: DVec2, offset: f64, mm: f64) {
        self.dim_text(a, b, offset, format!("{:.0}", mm));
    }

    /// A dimension with its own text ("8x125=1000").
    pub(crate) fn dim_text(&mut self, a: DVec2, b: DVec2, offset: f64, text: String) {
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

    /// A height mark: a line out from `at` to the right, its arrow and
    /// its height over it, as "+2,750".
    pub(crate) fn level(&mut self, at: DVec2, len: f64, z: f64, up: bool) {
        let end = at + DVec2::new(len, 0.0);
        self.line(at, end, Pen::Fine);
        let tip = end - DVec2::new(2.5, 0.0);
        let s = if up { 1.0 } else { -1.0 };
        self.line(tip, tip + DVec2::new(-1.2, 1.8 * s), Pen::Fine);
        self.line(tip, tip + DVec2::new(1.2, 1.8 * s), Pen::Fine);
        self.line(
            tip + DVec2::new(0.0, 1.8 * s),
            tip + DVec2::new(5.0, 1.8 * s),
            Pen::Fine,
        );
        self.text(
            tip + DVec2::new(0.6, 3.4 * s),
            &level_text(z),
            TEXT,
            Anchor::Start,
        );
    }

    /// A mark's number in its circle with its text to the right, from
    /// `at` (the circle's middle); the text's lines from the top. The
    /// height it takes, mm.
    pub(crate) fn mark(&mut self, at: DVec2, number: usize, lines: &[String]) -> f64 {
        self.circle(at, BUBBLE);
        self.text(at, &number.to_string(), 3.5, Anchor::Middle);
        let n = lines.len() as f64;
        let top = at.y + (n - 1.0) * 1.6;
        for (i, l) in lines.iter().enumerate() {
            self.text(
                DVec2::new(at.x + BUBBLE + 1.0, top - i as f64 * 3.2),
                l,
                TEXT,
                Anchor::Start,
            );
        }
        (n * 3.2).max(2.0 * BUBBLE)
    }
}

fn level_text(z: f64) -> String {
    let s = format!("{:.3}", z.abs()).replace('.', ",");
    if z < -5e-4 {
        format!("-{s}")
    } else {
        format!("+{s}")
    }
}

fn comma(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

/// A mark's lines: its bar, the pieces of all the elements, its role.
pub(crate) fn mark_lines(d: &Detail, b: &Bar) -> Vec<String> {
    // a run's lap on a line of its own, as the sample
    let text = b.text();
    let mut out: Vec<String> = match text.split_once(" (") {
        Some((bar, lap)) => vec![bar.to_string(), format!("({lap}")],
        None => vec![text],
    };
    let n = d.pieces();
    if n > 1 && !is_run(b) {
        let unit = if b.spacing.is_some() { " ks" } else { "" };
        out.push(format!("SPOLU = {n}x{}={}{unit}", b.count, n * b.count));
    }
    if !is_run(b) {
        out.push(format!("({} {})", b.role.words(), d.word()));
    }
    out
}

/// The drawing of the detail of view `view` in paper millimetres, its
/// top left corner at the origin.
pub fn drawing(view: ElementId, model: &Model) -> PlanView {
    let mut items = vec![];
    let mut p = Pen2 {
        items: &mut items,
        id: view,
    };
    let v = match model.get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => v,
        _ => return PlanView { items },
    };
    let k = 1.0 / v.scale.max(1.0);
    let Some(d) = v.detail_of.and_then(|id| detail_of(model, id)) else {
        let why: Vec<String> = match &*marks(model) {
            // the first few missing values, a line each
            Err(miss) => std::iter::once(format!(
                "{} ({}):",
                creabim_core::words::tr("The norm tables lack"),
                miss.len()
            ))
            .chain(miss.iter().take(5).cloned())
            .chain((miss.len() > 5).then(|| "…".to_string()))
            .collect(),
            Ok(_) => vec![creabim_core::words::tr(
                "The element of this detail is no longer a cast lintel, RC beam, ring beam, RC column or concrete stair.",
            )],
        };
        let name = model.get(view).map_or(String::new(), |e| e.name.clone());
        p.text(DVec2::ZERO, &name, TITLE, Anchor::Start);
        for (i, l) in why.iter().enumerate() {
            p.text(
                DVec2::new(0.0, -7.0 - i as f64 * 3.5),
                l,
                TEXT,
                Anchor::Start,
            );
        }
        return PlanView { items };
    };
    let nums = numbers(model);
    let num = |b: &Bar| nums.get(&b.key()).copied().unwrap_or(0);
    if let Some(s) = &d.stair {
        crate::rebarstair::drawing(&mut p, &d, s, k, &num);
        return PlanView { items };
    }
    if let Some(c) = &d.column {
        column_drawing(&mut p, &d, c, k, &num);
        return PlanView { items };
    }
    // the title, as the sample: "PREKLAD P3 – 1 ks", "DL. = 3,70 m"
    let title = if d.ring {
        d.title()
    } else {
        format!("{} – {} ks", d.title(), d.pieces())
    };
    p.text(DVec2::ZERO, &title, TITLE, Anchor::Start);
    let length = if d.ring {
        format!("DL. = {} bm", comma(d.length, 2))
    } else {
        format!("DL. = {} m", comma(d.length, 2))
    };
    p.text(DVec2::new(0.5, -5.5), &length, SUB, Anchor::Start);
    // sizes on paper
    let (b, h) = (d.width * 1000.0 * k, d.depth * 1000.0 * k);
    let (t_out, t_under) = (d.outside * 1000.0 * k, d.under * 1000.0 * k);
    let stirrups: Vec<&Bar> = d.bars.iter().filter(|x| x.role == Role::Stirrups).collect();
    let cover = d.cover().unwrap_or(25.0);
    let phi_w = stirrups.first().map_or(0.0, |s| s.phi);
    let top_y = -16.0;
    let mut x_sec = 6.0 + t_out;
    let mut bottom = top_y - h - t_under;
    if !d.ring {
        bottom = elevation(&mut p, &d, k, cover, phi_w, top_y) - 4.0;
        x_sec = 10.0 + d.length * 1000.0 * k + 34.0 + t_out;
    }
    let sec_bottom = section(&mut p, &d, k, cover, phi_w, x_sec, top_y, &num);
    // the ring beam's top level beside its section
    if d.ring {
        p.level(DVec2::new(x_sec + b, top_y), 14.0, d.top, true);
        p.dim(
            DVec2::new(x_sec + b + 6.0, top_y - h),
            DVec2::new(x_sec + b + 6.0, top_y),
            -3.0,
            d.depth * 1000.0,
        );
    }
    // the stirrups drawn out under the section
    let mut y = sec_bottom - 10.0;
    for s in &stirrups {
        y = stirrup_shape(&mut p, &d, s, k, x_sec, y, num(s)) - 6.0;
    }
    // the bars drawn out: under the elevation, a ring beam's under its
    // stirrups
    let mut y = if d.ring { y } else { bottom - 6.0 };
    let x0 = if d.ring { x_sec - t_out } else { 10.0 };
    let len_mm = d.length * 1000.0;
    for bar in rows(&d).into_iter().filter(|x| x.role != Role::Stirrups) {
        let lines = mark_lines(&d, bar);
        match bar.shape {
            Shape::Run { .. } => {
                // a broken line: running metres
                let (a, e) = (DVec2::new(x0, y), DVec2::new(x0 + 50.0, y));
                p.bar(vec![a, e]);
                let m = (a + e) / 2.0;
                for dx in [-0.8, 0.8] {
                    p.line(
                        m + DVec2::new(dx - 1.2, -1.6),
                        m + DVec2::new(dx + 1.2, 1.6),
                        Pen::Fine,
                    );
                }
                p.text(m + DVec2::new(6.0, 2.5), "bm", TEXT, Anchor::Middle);
                let used = p.mark(DVec2::new(x0 + BUBBLE, y - 4.0 - BUBBLE), num(bar), &lines);
                y -= 8.0 + used + 4.0;
            }
            Shape::Angle { a: la, b: lb } => {
                // an L: one leg along, the other down at its end
                let (a, c) = (DVec2::new(x0, y), DVec2::new(x0 + la * k, y));
                let e = c - DVec2::new(0.0, lb * k);
                p.bar(vec![a, c, e]);
                p.text(
                    (a + c) / 2.0 + DVec2::new(0.0, 2.5),
                    &format!("{:.0}", la),
                    TEXT,
                    Anchor::Middle,
                );
                p.vtext(
                    (c + e) / 2.0 + DVec2::new(2.5, 0.0),
                    &format!("{:.0}", lb),
                    TEXT,
                );
                let used = p.mark(
                    DVec2::new(c.x + 10.0 + BUBBLE, y - 3.0 - BUBBLE),
                    num(bar),
                    &lines,
                );
                y -= (lb * k).max(used) + 8.0;
            }
            Shape::Hooked { length, hook } => {
                // its ends bent up, the length over them under it
                let y0 = y - hook * k;
                let start = 10.0 + (len_mm - length) / 2.0 * k;
                let end = start + length * k;
                p.bar(vec![
                    DVec2::new(start, y),
                    DVec2::new(start, y0),
                    DVec2::new(end, y0),
                    DVec2::new(end, y),
                ]);
                p.text(
                    DVec2::new((start + end) / 2.0, y0 + 2.5),
                    &format!("{length:.0}"),
                    TEXT,
                    Anchor::Middle,
                );
                for x in [start - 2.5, end + 2.5] {
                    p.vtext(DVec2::new(x, (y + y0) / 2.0), &format!("{hook:.0}"), TEXT);
                }
                let mid = 10.0 + len_mm * k / 2.0;
                let used = p.mark(DVec2::new(mid - 14.0, y0 - 3.0 - BUBBLE), num(bar), &lines);
                y -= hook * k + 6.0 + used + 6.0;
            }
            _ => {
                let l = bar.length();
                let start = 10.0 + (len_mm - l) / 2.0 * k;
                let (a, e) = (DVec2::new(start, y), DVec2::new(start + l * k, y));
                p.bar(vec![a, e]);
                p.text(
                    (a + e) / 2.0 + DVec2::new(0.0, 2.5),
                    &format!("{:.0}", l),
                    TEXT,
                    Anchor::Middle,
                );
                let mid = 10.0 + len_mm * k / 2.0;
                let used = p.mark(DVec2::new(mid - 14.0, y - 3.0 - BUBBLE), num(bar), &lines);
                y -= 6.0 + used + 6.0;
            }
        }
    }
    PlanView { items }
}

/// A column's detail, as the office's sample draws one ("STĹP S1",
/// vystuzeZBprvkov.dxf): its elevation from the footing up with the
/// longitudinal bars bent over at the top, the starter bars from the
/// footing lapped with them, the links and their spacings; its levels;
/// beside it each bar drawn out upright with its length and mark; its
/// section with the bars and the link, and the link drawn out.
fn column_drawing(p: &mut Pen2, d: &Detail, c: &ColumnPart, k: f64, num: &dyn Fn(&Bar) -> usize) {
    let title = format!("{} – {} ks", d.title(), d.pieces());
    p.text(DVec2::ZERO, &title, TITLE, Anchor::Start);
    p.text(
        DVec2::new(0.5, -5.5),
        &format!("{:.0}x{:.0} mm", d.width * 1000.0, d.depth * 1000.0),
        SUB,
        Anchor::Start,
    );
    let links: Vec<&Bar> = d.bars.iter().filter(|x| x.role == Role::Stirrups).collect();
    let cover = d.cover().unwrap_or(25.0);
    let phi_w = links.first().map_or(0.0, |s| s.phi);
    let vertical = d.bars.iter().find(|x| x.role == Role::Vertical);
    let starters = d.bars.iter().find(|x| x.role == Role::Starters);
    let height = d.length * 1000.0;
    let (b, h) = (d.width * 1000.0 * k, d.depth * 1000.0 * k);
    let x0 = 30.0;
    let top = -24.0;
    let foot = top - height * k;
    // the column, the footing under it
    p.rect(DVec2::new(x0, foot), DVec2::new(x0 + b, top), Pen::Cut);
    let fd = c.footing * 1000.0 * k;
    // a column in a wall stands on the plinth over its strip: the
    // footing's top lies that much lower
    let gap = c.gap * 1000.0 * k;
    let ftop = foot - gap;
    if fd > 1e-6 {
        let fw = (c.footing_width * 1000.0 * k).max(b + 8.0);
        let fx = x0 + b / 2.0 - fw / 2.0;
        p.rect(
            DVec2::new(fx, ftop - fd),
            DVec2::new(fx + fw, ftop),
            Pen::Projection,
        );
    }
    // the levels: top, foot, the footing's underside
    // on the right, clear of the links' spacings on the left
    let fr = if fd > 1e-6 {
        x0 + b / 2.0 + (c.footing_width * 1000.0 * k).max(b + 8.0) / 2.0
    } else {
        x0 + b
    };
    p.level(DVec2::new(x0 + b, top), 14.0, d.top, true);
    p.level(DVec2::new(fr, foot), 10.0, c.bottom, true);
    if fd > 1e-6 {
        if gap > 1e-6 {
            p.level(DVec2::new(fr, ftop), 10.0, c.bottom - c.gap, true);
        }
        p.level(
            DVec2::new(fr, ftop - fd),
            10.0,
            c.bottom - c.gap - c.footing,
            false,
        );
    }
    let inset = |phi: f64| (cover + phi_w + phi / 2.0) * k;
    // the longitudinal bars, each bent over into the beam at the top
    if let Some(v) = vertical {
        if let Shape::Angle { a, b: leg } = v.shape {
            let i = inset(v.phi);
            let yt = foot + a * k;
            p.bar(vec![
                DVec2::new(x0 + i, foot),
                DVec2::new(x0 + i, yt),
                DVec2::new(x0 + i + leg * k, yt),
            ]);
            p.bar(vec![
                DVec2::new(x0 + b - i, foot),
                DVec2::new(x0 + b - i, yt - v.phi * k),
                DVec2::new(x0 + b - i - leg * k, yt - v.phi * k),
            ]);
        }
    }
    // the starter bars from the footing, bent at its bottom, lapped up
    if let Some(st) = starters {
        if let Shape::Angle { a, b: leg } = st.shape {
            let i = inset(st.phi) + st.phi * k * 1.5;
            let low = ftop - fd + c.starter_low * k;
            let yt = low + a * k;
            let lap = (yt - foot) / k;
            p.bar(vec![
                DVec2::new(x0 + i - leg * k, low),
                DVec2::new(x0 + i, low),
                DVec2::new(x0 + i, yt),
            ]);
            p.bar(vec![
                DVec2::new(x0 + b - i + leg * k, low),
                DVec2::new(x0 + b - i, low),
                DVec2::new(x0 + b - i, yt),
            ]);
            // the lap above the foot
            p.dim(
                DVec2::new(x0 + b + 4.0, foot),
                DVec2::new(x0 + b + 4.0, yt),
                0.0,
                lap.round(),
            );
        }
    }
    // the links across, their spacings chained on the left
    if let Some(l) = links.first() {
        let places = rebar::stirrup_places(height, cover, l.spacing.unwrap_or(0.0), &l.zones);
        for z in &places {
            let y = foot + z * k;
            p.line(
                DVec2::new(x0 + cover * k, y),
                DVec2::new(x0 + b - cover * k, y),
                Pen::Projection,
            );
        }
        let xd = x0 - 4.0;
        let mut i = 0;
        let mut from = 0.0;
        while i < places.len() {
            let gap = places[i] - from;
            let mut j = i;
            while j + 1 < places.len() && (places[j + 1] - places[j] - gap).abs() < 1.0 && i > 0 {
                j += 1;
            }
            let n = j - i + 1;
            let to = places[j];
            let text = if n > 1 {
                format!("{n}x{:.0}={:.0}", gap, to - from)
            } else {
                format!("{:.0}", to - from)
            };
            p.dim_text(
                DVec2::new(xd, foot + to * k),
                DVec2::new(xd, foot + from * k),
                0.0,
                text,
            );
            from = to;
            i = j + 1;
        }
        if height - from > 1.0 {
            p.dim(
                DVec2::new(xd, foot + height * k),
                DVec2::new(xd, foot + from * k),
                0.0,
                (height - from).round(),
            );
        }
    }
    // its height
    p.dim(
        DVec2::new(x0 - 14.0, top),
        DVec2::new(x0 - 14.0, foot),
        0.0,
        height.round(),
    );
    // each bar drawn out upright where it lies, its length and mark
    let mut x = x0 + b + 36.0;
    for bar in [vertical, starters].into_iter().flatten() {
        let Shape::Angle { a, b: leg } = bar.shape else {
            continue;
        };
        let (y0, y1, at_top) = if bar.role == Role::Vertical {
            (foot, foot + a * k, true)
        } else {
            let low = ftop - fd + c.starter_low * k;
            (low, low + a * k, false)
        };
        let corner = if at_top { y1 } else { y0 };
        let (s0, s1) = if at_top {
            (DVec2::new(x, y0), DVec2::new(x, y1))
        } else {
            (DVec2::new(x, y1), DVec2::new(x, y0))
        };
        p.bar(vec![s0, s1, DVec2::new(x + leg * k, corner)]);
        p.vtext(
            DVec2::new(x - 2.5, (y0 + y1) / 2.0),
            &format!("{:.0}", a),
            TEXT,
        );
        p.text(
            DVec2::new(x + leg * k / 2.0, corner + if at_top { 1.5 } else { -3.5 }),
            &format!("{:.0}", leg),
            TEXT,
            Anchor::Middle,
        );
        let lines = mark_lines(d, bar);
        p.mark(
            DVec2::new(x + 4.0 + BUBBLE, (y0 + y1) / 2.0),
            num(bar),
            &lines,
        );
        x += 62.0;
    }
    // the section beside, the link drawn out under it
    let xs = x + 4.0;
    p.rect(DVec2::new(xs, top - h), DVec2::new(xs + b, top), Pen::Cut);
    if let Some(l) = links.first() {
        if let Shape::Stirrup {
            width, height: hh, ..
        } = l.shape
        {
            let lo = DVec2::new(xs + (b - width * k) / 2.0, top - h + (h - hh * k) / 2.0);
            let hi = lo + DVec2::new(width * k, hh * k);
            p.bar(vec![
                lo,
                DVec2::new(hi.x, lo.y),
                hi,
                DVec2::new(lo.x, hi.y),
                lo,
            ]);
        }
        p.text(
            DVec2::new(xs + b + 2.0, top - h / 2.0),
            &num(l).to_string(),
            TEXT,
            Anchor::Start,
        );
    }
    if let Some(v) = vertical {
        let r = (v.phi / 2.0 * k).max(0.35);
        let i = inset(v.phi);
        let (nx, ny) = c.along;
        let (x1, x2) = (xs + i, xs + b - i);
        let (y1, y2) = (top - h + i, top - i);
        let at = |t: usize, n: usize| {
            if n <= 1 {
                0.5
            } else {
                t as f64 / (n - 1) as f64
            }
        };
        for t in 0..nx.max(1) {
            let xx = x1 + (x2 - x1) * at(t, nx);
            p.dot(DVec2::new(xx, y1), r);
            p.dot(DVec2::new(xx, y2), r);
        }
        for t in 1..ny.saturating_sub(1) {
            let yy = y1 + (y2 - y1) * at(t, ny);
            p.dot(DVec2::new(x1, yy), r);
            p.dot(DVec2::new(x2, yy), r);
        }
        p.text(
            DVec2::new(xs + b / 2.0, top + 2.5),
            &num(v).to_string(),
            TEXT,
            Anchor::Middle,
        );
    }
    let y = top - h - 6.0;
    p.dim(
        DVec2::new(xs, y),
        DVec2::new(xs + b, y),
        0.0,
        d.width * 1000.0,
    );
    p.dim(
        DVec2::new(xs + b + 6.0, top - h),
        DVec2::new(xs + b + 6.0, top),
        0.0,
        d.depth * 1000.0,
    );
    let mut y = y - 12.0;
    for l in &links {
        y = stirrup_shape(p, d, l, k, xs, y, num(l)) - 6.0;
    }
}

/// A lintel's elevation from `top`: the concrete, the insulation under
/// it, its bearings on the wall, the bars and stirrups, the dimensions
/// and levels. The lowest y it takes.
fn elevation(p: &mut Pen2, d: &Detail, k: f64, cover: f64, phi_w: f64, top: f64) -> f64 {
    let x0 = 10.0;
    let l = d.length * 1000.0 * k;
    let h = d.depth * 1000.0 * k;
    let under = d.under * 1000.0 * k;
    let a = d.bearing * 1000.0 * k;
    let bot = top - h;
    // the concrete and the insulation under it
    p.rect(DVec2::new(x0, bot), DVec2::new(x0 + l, top), Pen::Cut);
    if under > 1e-6 {
        p.rect(
            DVec2::new(x0, bot - under),
            DVec2::new(x0 + l, bot),
            Pen::Fine,
        );
    }
    // the wall it rests on and the opening's jambs
    let foot = bot - under;
    let down = 8.0;
    for x in [x0, x0 + l] {
        p.line(DVec2::new(x, foot), DVec2::new(x, foot - down), Pen::Fine);
    }
    for x in [x0 + a, x0 + l - a] {
        p.line(
            DVec2::new(x, foot),
            DVec2::new(x, foot - down),
            Pen::Projection,
        );
    }
    p.line(DVec2::new(x0 - 6.0, foot), DVec2::new(x0, foot), Pen::Fine);
    p.line(
        DVec2::new(x0 + l, foot),
        DVec2::new(x0 + l + 6.0, foot),
        Pen::Fine,
    );
    // the bars, centred along it
    let len_mm = d.length * 1000.0;
    for bar in d.bars.iter() {
        let y_of = |from_top: bool| {
            let inset = (cover + phi_w + bar.phi / 2.0) * k;
            if from_top {
                top - inset
            } else {
                bot + inset
            }
        };
        match (bar.role, bar.shape) {
            (Role::Top, Shape::Straight { length })
            | (Role::Bottom, Shape::Straight { length }) => {
                let y = y_of(bar.role == Role::Top);
                let s = x0 + (len_mm - length) / 2.0 * k;
                p.bar(vec![DVec2::new(s, y), DVec2::new(s + length * k, y)]);
            }
            (_, Shape::Hooked { length, hook }) => {
                let y = y_of(bar.role == Role::Top);
                let s = x0 + (len_mm - length) / 2.0 * k;
                let e = s + length * k;
                let up = if bar.role == Role::Top { -hook } else { hook } * k;
                p.bar(vec![
                    DVec2::new(s, y + up),
                    DVec2::new(s, y),
                    DVec2::new(e, y),
                    DVec2::new(e, y + up),
                ]);
            }
            (Role::Distribution, Shape::Straight { length }) => {
                // skin bars: evenly up the lower half (to the neutral
                // axis), one line per level
                let s = x0 + (len_mm - length) / 2.0 * k;
                for y in distribution_levels(d, bar, bot, top, (cover + phi_w) * k, k) {
                    p.bar(vec![DVec2::new(s, y), DVec2::new(s + length * k, y)]);
                }
            }
            (Role::Stirrups, _) => {
                let s = bar.spacing.unwrap_or(150.0);
                for at in rebar::stirrup_places(len_mm, cover, s, &bar.zones) {
                    let x = x0 + at * k;
                    p.line(
                        DVec2::new(x, bot + cover * k),
                        DVec2::new(x, top - cover * k),
                        Pen::Fine,
                    );
                }
            }
            _ => {}
        }
    }
    // the levels of its top and underside
    p.level(DVec2::new(x0 + l, top), 16.0, d.top, true);
    p.level(DVec2::new(x0 + l, bot), 16.0, d.top - d.depth, false);
    // the height on the right, the bearings, the opening and the whole
    // length under it
    p.dim(
        DVec2::new(x0 + l + 9.0, bot),
        DVec2::new(x0 + l + 9.0, top),
        -2.0,
        d.depth * 1000.0,
    );
    let mut y1 = foot - down - 2.0;
    // the stirrups' places: equal spaces as "8x125=1000"
    if let Some(st) = d.bars.iter().find(|b| b.role == Role::Stirrups) {
        let at = rebar::stirrup_places(len_mm, cover, st.spacing.unwrap_or(150.0), &st.zones);
        if at.len() > 1 {
            // from the first stirrup to the last (the cover is the notes')
            let marks: Vec<f64> = at.clone();
            // runs of equal spaces
            let mut i = 0;
            while i + 1 < marks.len() {
                let sp = marks[i + 1] - marks[i];
                let mut j = i + 1;
                while j + 1 < marks.len() && ((marks[j + 1] - marks[j]) - sp).abs() < 0.5 {
                    j += 1;
                }
                let n = j - i;
                let text = if n > 1 {
                    format!("{n}x{:.0}={:.0}", sp, sp * n as f64)
                } else {
                    format!("{:.0}", sp)
                };
                p.dim_text(
                    DVec2::new(x0 + marks[i] * k, y1),
                    DVec2::new(x0 + marks[j] * k, y1),
                    0.0,
                    text,
                );
                i = j;
            }
            y1 -= 6.0;
        }
    }
    let bearing = d.bearing * 1000.0;
    let pts = [
        (x0, 0.0),
        (x0 + a, bearing),
        (x0 + l - a, len_mm - 2.0 * bearing),
        (x0 + l, bearing),
    ];
    for w in pts.windows(2) {
        if w[1].1 > 1e-6 {
            p.dim(DVec2::new(w[0].0, y1), DVec2::new(w[1].0, y1), 0.0, w[1].1);
        }
    }
    p.dim(
        DVec2::new(x0, y1 - 6.0),
        DVec2::new(x0 + l, y1 - 6.0),
        0.0,
        len_mm,
    );
    y1 - 9.0
}

/// The section from `x` (the concrete's left face, the outside) and
/// `top`: the insulation, the concrete, the stirrups and the bars as
/// dots, the bars' numbers over and under it, its sizes. The lowest y it
/// takes.
#[allow(clippy::too_many_arguments)]
fn section(
    p: &mut Pen2,
    d: &Detail,
    k: f64,
    cover: f64,
    phi_w: f64,
    x: f64,
    top: f64,
    num: &dyn Fn(&Bar) -> usize,
) -> f64 {
    let (b, h) = (d.width * 1000.0 * k, d.depth * 1000.0 * k);
    let (out, under) = (d.outside * 1000.0 * k, d.under * 1000.0 * k);
    let bot = top - h;
    p.rect(DVec2::new(x, bot), DVec2::new(x + b, top), Pen::Cut);
    if out > 1e-6 {
        p.rect(
            DVec2::new(x - out, bot - under),
            DVec2::new(x, top),
            Pen::Fine,
        );
    }
    if under > 1e-6 {
        p.rect(
            DVec2::new(x, bot - under),
            DVec2::new(x + b, bot),
            Pen::Fine,
        );
    }
    // the stirrups, the inner one narrower, their hooks in the top left
    for s in d.bars.iter().filter(|s| s.role == Role::Stirrups) {
        let Shape::Stirrup { width, height, .. } = s.shape else {
            continue;
        };
        let (w, hh) = (width * k, height * k);
        let lo = DVec2::new(x + (b - w) / 2.0, bot + cover * k);
        let hi = lo + DVec2::new(w, hh);
        p.bar(vec![
            lo,
            DVec2::new(hi.x, lo.y),
            hi,
            DVec2::new(lo.x, hi.y),
            lo,
        ]);
        let c = DVec2::new(lo.x, hi.y);
        let t = (3.0 * phi_w * k).max(0.8);
        p.bar(vec![c, c + DVec2::new(t, -t)]);
        p.bar(vec![c, c + DVec2::new(t * 0.4, -t * 1.2)]);
    }
    // the bars as dots, evenly across inside the stirrups; a ring beam's
    // runs merged into one mark lie in both rows
    let runs = d.bars.iter().filter(|b| is_run(b)).count();
    let inside = |phi: f64| (cover + phi_w + phi / 2.0) * k;
    for bar in d.bars.iter() {
        let from_top = match bar.role {
            Role::Top => true,
            Role::Bottom => false,
            _ => continue,
        };
        let both = is_run(bar) && runs == 1;
        let rows: &[bool] = if both {
            &[true, false]
        } else if from_top {
            &[true]
        } else {
            &[false]
        };
        let r = (bar.phi / 2.0 * k).max(0.35);
        for up in rows {
            // a ring beam's bars of one mark: half over, half under
            let n = match (both, *up) {
                (true, true) => bar.count / 2,
                (true, false) => bar.count - bar.count / 2,
                _ => bar.count,
            }
            .max(1);
            let y = if *up {
                top - inside(bar.phi)
            } else {
                bot + inside(bar.phi)
            };
            let (x1, x2) = (x + inside(bar.phi), x + b - inside(bar.phi));
            for i in 0..n {
                let t = if n == 1 {
                    0.5
                } else {
                    i as f64 / (n - 1) as f64
                };
                p.dot(DVec2::new(x1 + (x2 - x1) * t, y), r);
            }
            let ty = if *up { top + 2.5 } else { bot - under - 2.5 };
            p.text(
                DVec2::new(x + b / 2.0, ty),
                &num(bar).to_string(),
                TEXT,
                Anchor::Middle,
            );
        }
    }
    // skin bars on both side faces
    for bar in d.bars.iter().filter(|b| b.role == Role::Distribution) {
        let r = (bar.phi / 2.0 * k).max(0.35);
        let levels = distribution_levels(d, bar, bot, top, (cover + phi_w) * k, k);
        for y in &levels {
            p.dot(DVec2::new(x + inside(bar.phi), *y), r);
            p.dot(DVec2::new(x + b - inside(bar.phi), *y), r);
        }
        if let Some(y) = levels.last() {
            p.text(
                DVec2::new(x - 2.0, *y),
                &num(bar).to_string(),
                TEXT,
                Anchor::Middle,
            );
        }
    }
    // the stirrups' numbers on the right
    for (i, s) in d
        .bars
        .iter()
        .filter(|s| s.role == Role::Stirrups)
        .enumerate()
    {
        p.text(
            DVec2::new(x + b + 2.0, top - h / 2.0 + 1.5 - i as f64 * 3.0),
            &num(s).to_string(),
            TEXT,
            Anchor::Start,
        );
    }
    // its widths under it
    let y = bot - under - 8.0;
    if out > 1e-6 {
        p.dim(
            DVec2::new(x - out, y),
            DVec2::new(x, y),
            0.0,
            d.outside * 1000.0,
        );
    }
    p.dim(
        DVec2::new(x, y),
        DVec2::new(x + b, y),
        0.0,
        d.width * 1000.0,
    );
    if out > 1e-6 {
        p.dim(
            DVec2::new(x - out, y - 5.0),
            DVec2::new(x + b, y - 5.0),
            0.0,
            (d.width + d.outside) * 1000.0,
        );
        return y - 7.0;
    }
    y - 2.0
}

/// A stirrup drawn by its legs from its top at `y`: its sizes by its
/// legs and hooks, its number and its text beside it. The lowest y it
/// takes.
fn stirrup_shape(p: &mut Pen2, d: &Detail, s: &Bar, k: f64, x: f64, y: f64, number: usize) -> f64 {
    let Shape::Stirrup {
        width,
        height,
        hook,
    } = s.shape
    else {
        return y;
    };
    let (w, h) = (width * k, height * k);
    let lo = DVec2::new(x, y - h);
    let hi = DVec2::new(x + w, y);
    let c = DVec2::new(lo.x, hi.y);
    let t = hook * k;
    p.bar(vec![
        c + DVec2::new(t * 0.7, -t * 0.7),
        c,
        lo,
        DVec2::new(hi.x, lo.y),
        hi,
        c,
        c + DVec2::new(t * 0.3, -t * 0.95),
    ]);
    p.text(
        DVec2::new(x + w / 2.0, lo.y - 2.2),
        &format!("{:.0}", width),
        TEXT,
        Anchor::Middle,
    );
    p.text(
        DVec2::new(x + w / 2.0, hi.y + 2.2),
        &format!("{:.0}", width),
        TEXT,
        Anchor::Middle,
    );
    p.vtext(
        DVec2::new(x - 2.2, y - h / 2.0),
        &format!("{:.0}", height),
        TEXT,
    );
    p.vtext(
        DVec2::new(x + w + 2.2, y - h / 2.0),
        &format!("{:.0}", height),
        TEXT,
    );
    p.text(
        DVec2::new(x + w + 4.0, y + 1.0),
        &format!("{0:.0}/{0:.0}", hook),
        TEXT,
        Anchor::Start,
    );
    let lines = mark_lines(d, s);
    let used = p.mark(DVec2::new(x - 1.0, lo.y - 6.0 - BUBBLE), number, &lines);
    lo.y - 6.0 - used
}

// ---- the list of reinforcement (výkaz výstuže) ----

/// One row of the list of reinforcement: a bar mark of the project with
/// the pieces of it on the drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct ListRow {
    pub number: usize,
    pub phi: f64,
    /// One bar's length, m; none for bars run in running metres ("bm").
    pub length: Option<f64>,
    pub count: usize,
    /// All of it, m.
    pub metres: f64,
}

/// The sheet the view `view` is placed on.
pub fn sheet_of_view(model: &Model, view: ElementId) -> Option<ElementId> {
    model.iter().find_map(|e| match &e.kind {
        ElementKind::Viewport(vp) if vp.view == view => Some(vp.sheet),
        _ => None,
    })
}

/// The details placed on `sheet`, each once; on none, every detail.
pub fn details_on(model: &Model, sheet: Option<ElementId>) -> Vec<Detail> {
    let all = details(model);
    let Some(sheet) = sheet else {
        return all.to_vec();
    };
    let mut out: Vec<Detail> = vec![];
    for e in model.iter() {
        let ElementKind::Viewport(vp) = &e.kind else {
            continue;
        };
        if vp.sheet != sheet {
            continue;
        }
        let Some(ElementKind::View(v)) = model.get(vp.view).map(|x| &x.kind) else {
            continue;
        };
        let (true, Some(id)) = (is_detail(v), v.detail_of) else {
            continue;
        };
        if let Some(d) = all.iter().find(|d| d.ids.contains(&id)) {
            if !out.iter().any(|o| o.ids == d.ids) {
                out.push(d.clone());
            }
        }
    }
    out
}

/// The list's rows of `ds`: each bar mark once by its number, its pieces
/// (of all the elements of each detail) and metres summed.
pub fn list_rows(model: &Model, ds: &[Detail]) -> Vec<ListRow> {
    let nums = numbers(model);
    let mut out: Vec<ListRow> = vec![];
    for d in ds {
        let n = d.pieces();
        for b in &d.bars {
            let number = nums.get(&b.key()).copied().unwrap_or(0);
            let metres = b.metres() * n as f64;
            let count = if is_run(b) { 0 } else { b.count * n };
            match out.iter_mut().find(|r| r.number == number) {
                Some(r) => {
                    r.count += count;
                    r.metres += metres;
                }
                None => out.push(ListRow {
                    number,
                    phi: b.phi,
                    length: (!is_run(b)).then(|| b.length() / 1000.0),
                    count,
                    metres,
                }),
            }
        }
    }
    out.sort_by_key(|r| r.number);
    out
}

/// The diameters the rows use, smallest first.
fn diameters(rows: &[ListRow]) -> Vec<f64> {
    let mut v: Vec<f64> = vec![];
    for r in rows {
        if !v.contains(&r.phi) {
            v.push(r.phi);
        }
    }
    v.sort_by(f64::total_cmp);
    v
}

/// A column's totals: metres, kg a metre, kg.
fn column_totals(rows: &[ListRow], phi: f64) -> (f64, f64, f64) {
    let m: f64 = rows.iter().filter(|r| r.phi == phi).map(|r| r.metres).sum();
    let m = (m * 100.0).round() / 100.0;
    let per = creabim_core::rebar::kg_per_m(phi);
    (m, per, ((m * per) * 100.0).round() / 100.0)
}

fn phi_name(phi: f64) -> String {
    format!("R{}", phi.round() as i64)
}

/// The list as a drawing in paper millimetres (its title's top left at
/// the origin), as George's sample "výkaz výstuže": Pol., Prierez mm,
/// Dĺžka m, ks, then each diameter's metres under "TYP VÝSTUŽE B500B";
/// under it the metres, kg a metre and kg of each diameter and the
/// weight of it all, and the notes of the steel, concrete and cover.
pub fn list_drawing(view: ElementId, model: &Model) -> PlanView {
    let mut items = vec![];
    let mut p = Pen2 {
        items: &mut items,
        id: view,
    };
    let ds = details_on(model, sheet_of_view(model, view));
    let rows = list_rows(model, &ds);
    let phis = diameters(&rows);
    const LEFT: [f64; 4] = [12.0, 16.0, 14.0, 12.0];
    const COL: f64 = 20.0;
    const ROW: f64 = 6.0;
    const HEAD: f64 = 8.0;
    let x_phi = LEFT.iter().sum::<f64>();
    let width = x_phi + COL * phis.len().max(1) as f64;
    p.text(DVec2::new(0.0, 3.0), "VÝKAZ VÝSTUŽE", TITLE, Anchor::Start);
    let top = -3.0;
    let body = top - 2.0 * HEAD;
    let foot = body - ROW * rows.len().max(1) as f64;
    let bottom = foot - 4.0 * ROW;
    let line = |p: &mut Pen2, y: f64, x0: f64, heavy: bool| {
        p.line(
            DVec2::new(x0, y),
            DVec2::new(width, y),
            if heavy { Pen::Cut } else { Pen::Fine },
        )
    };
    // the frame and the heavy lines between head, body and foot
    p.rect(DVec2::new(0.0, bottom), DVec2::new(width, top), Pen::Cut);
    line(&mut p, body, 0.0, true);
    line(&mut p, foot, 0.0, true);
    line(&mut p, top - HEAD, x_phi, false);
    for i in 1..rows.len() {
        line(&mut p, body - ROW * i as f64, 0.0, false);
    }
    for i in 1..4 {
        let heavy = i == 3;
        line(&mut p, foot - ROW * i as f64, 0.0, heavy);
    }
    // the columns: the left ones down to the foot, the diameters' to the
    // last row but one (the weight of it all spans them)
    let mut x = 0.0;
    for w in LEFT.iter().take(3) {
        x += w;
        p.line(DVec2::new(x, top), DVec2::new(x, foot), Pen::Fine);
    }
    p.line(DVec2::new(x_phi, top), DVec2::new(x_phi, bottom), Pen::Cut);
    for i in 1..phis.len() {
        let x = x_phi + COL * i as f64;
        p.line(
            DVec2::new(x, top - HEAD),
            DVec2::new(x, foot - 3.0 * ROW),
            Pen::Fine,
        );
    }
    // the heading
    let mid = |i: usize| LEFT[..i].iter().sum::<f64>() + LEFT[i] / 2.0;
    let hy = top - HEAD;
    for (i, t) in ["Pol.", "Prierez\nmm", "Dĺžka\nm", "ks"].iter().enumerate() {
        let lines: Vec<&str> = t.split('\n').collect();
        let n = lines.len() as f64;
        for (k, l) in lines.iter().enumerate() {
            p.text(
                DVec2::new(mid(i), hy + (n - 1.0) * 1.7 - k as f64 * 3.4),
                l,
                TEXT,
                Anchor::Middle,
            );
        }
    }
    p.text(
        DVec2::new((x_phi + width) / 2.0, top - HEAD / 2.0),
        &format!("TYP VÝSTUŽE {}", creabim_core::rebar::STEEL),
        TEXT,
        Anchor::Middle,
    );
    let col_mid = |i: usize| x_phi + COL * i as f64 + COL / 2.0;
    for (i, phi) in phis.iter().enumerate() {
        p.text(
            DVec2::new(col_mid(i), top - HEAD * 1.5),
            &phi_name(*phi),
            TEXT,
            Anchor::Middle,
        );
    }
    // the rows
    for (k, r) in rows.iter().enumerate() {
        let y = body - ROW * k as f64 - ROW / 2.0;
        let length = r.length.map_or("bm".to_string(), |l| comma(l, 2));
        let count = if r.length.is_some() {
            r.count.to_string()
        } else {
            String::new()
        };
        for (i, t) in [
            r.number.to_string(),
            format!("{}", r.phi.round() as i64),
            length,
            count,
        ]
        .iter()
        .enumerate()
        {
            p.text(DVec2::new(mid(i), y), t, TEXT, Anchor::Middle);
        }
        if let Some(i) = phis.iter().position(|x| *x == r.phi) {
            p.text(
                DVec2::new(col_mid(i), y),
                &comma(r.metres, 2),
                TEXT,
                Anchor::Middle,
            );
        }
    }
    // the foot
    let labels = ["Dĺžka celkom v m", "Váha kg/m", "Váha kg", "Váha spolu kg"];
    let mut all = 0.0;
    for (k, l) in labels.iter().enumerate() {
        let y = foot - ROW * k as f64 - ROW / 2.0;
        p.text(DVec2::new(1.5, y), l, TEXT, Anchor::Start);
        if k == 3 {
            continue;
        }
        for (i, phi) in phis.iter().enumerate() {
            let (m, per, kg) = column_totals(&rows, *phi);
            if k == 2 {
                all += kg;
            }
            let t = match k {
                0 => comma(m, 2),
                1 => comma(per, 3),
                _ => comma(kg, 2),
            };
            p.text(DVec2::new(col_mid(i), y), &t, TEXT, Anchor::Middle);
        }
    }
    p.text(
        DVec2::new((x_phi + width) / 2.0, foot - ROW * 3.5),
        &format!("{:.0}", all),
        TEXT,
        Anchor::Middle,
    );
    // the notes: the steel, the concrete, the cover
    let mut y = bottom - 8.0;
    p.text(
        DVec2::new(0.0, y),
        creabim_core::rebar::STEEL,
        TITLE,
        Anchor::Start,
    );
    y -= 7.0;
    let concrete = crate::statics::settings(model).concrete;
    if !concrete.is_empty() {
        p.text(
            DVec2::new(0.0, y),
            &format!("BETÓN {concrete}"),
            TITLE,
            Anchor::Start,
        );
        y -= 7.0;
    }
    let mut covers: Vec<f64> = ds.iter().filter_map(Detail::cover).collect();
    covers.sort_by(f64::total_cmp);
    covers.dedup();
    if let (Some(lo), Some(hi)) = (covers.first(), covers.last()) {
        let t = if (hi - lo).abs() < 0.5 {
            format!("KRYTIE VÝSTUŽE {lo:.0} mm")
        } else {
            format!("KRYTIE VÝSTUŽE {lo:.0} – {hi:.0} mm")
        };
        p.text(DVec2::new(0.0, y), &t, SUB, Anchor::Start);
        y -= 6.0;
    }
    for t in mandrel_notes(&ds) {
        p.text(DVec2::new(0.0, y), &t, TEXT, Anchor::Start);
        y -= 5.0;
    }
    PlanView { items }
}

/// The bends' least mandrels (STN EN 1992-1-1, tab. 8.1N), the ring
/// beams' corner bars' by (8.1).
fn mandrel_notes(ds: &[Detail]) -> Vec<String> {
    let bent = |b: &Bar| !matches!(b.shape, Shape::Straight { .. } | Shape::Run { .. });
    if !ds.iter().flat_map(|d| d.bars.iter()).any(bent) {
        return vec![];
    }
    let mut out = vec!["PRIEMER TŔŇA OHYBOV: 4Ø DO Ø16, 7Ø NAD Ø16".to_string()];
    out.extend(ds.iter().filter_map(|d| {
        let (phi, mm) = d.mandrel?;
        Some(format!(
            "ROHOVÉ PRÚTY VENCA {} ØR{phi:.0}: TŔŇ {mm:.0} mm",
            d.mark
        ))
    }));
    out
}

/// The diameters a table of the list may have a column for.
const PHI_COLUMNS: [(f64, &str); 11] = [
    (6.0, "R6"),
    (8.0, "R8"),
    (10.0, "R10"),
    (12.0, "R12"),
    (14.0, "R14"),
    (16.0, "R16"),
    (18.0, "R18"),
    (20.0, "R20"),
    (22.0, "R22"),
    (25.0, "R25"),
    (32.0, "R32"),
];

/// The list of the whole project as a table (for the exports).
pub fn list_schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row, Schedule};
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let rows = list_rows(model, &details(model));
    let phis = diameters(&rows);
    let shown: Vec<(f64, &'static str)> = PHI_COLUMNS
        .iter()
        .copied()
        .filter(|(p, _)| phis.contains(p))
        .collect();
    let mut columns = vec![
        col("Mark", 12.0, true),
        col("Diameter mm", 16.0, true),
        col("Length m", 14.0, true),
        col("Pieces", 12.0, true),
    ];
    columns.extend(shown.iter().map(|(_, t)| col(t, 20.0, true)));
    let id = details(model).first().map_or(ElementId::NIL, |d| d.ids[0]);
    let out: Vec<Row> = rows
        .iter()
        .map(|r| {
            let mut cells = vec![
                r.number.to_string(),
                format!("{}", r.phi.round() as i64),
                r.length.map_or("bm".to_string(), |l| comma(l, 2)),
                if r.length.is_some() {
                    r.count.to_string()
                } else {
                    String::new()
                },
            ];
            cells.extend(shown.iter().map(|(p, _)| {
                if *p == r.phi {
                    comma(r.metres, 2)
                } else {
                    String::new()
                }
            }));
            Row {
                id,
                cells,
                group: false,
            }
        })
        .collect();
    let mut totals = vec![String::new(); 4];
    totals.extend(shown.iter().map(|(p, _)| {
        let (_, _, kg) = column_totals(&rows, *p);
        format!("{} kg", comma(kg, 2))
    }));
    Schedule {
        category: ScheduleCategory::RebarList,
        columns,
        listed: out.len(),
        rows: out,
        totals,
        above_totals: vec![],
    }
}

/// The reinforcement for the take-off (category "Reinforcement", where
/// the KARI meshes are): each diameter's bars on a storey, their running
/// metres and kilograms.
pub fn takeoff_lines(model: &Model) -> Vec<creabim_core::takeoff::Line> {
    let ds = details(model);
    // (level, φ) → metres
    let mut sums: Vec<(Option<ElementId>, f64, f64, ElementId)> = vec![];
    for d in ds.iter() {
        let level = match model.get(d.ids[0]).map(|e| &e.kind) {
            Some(ElementKind::Stair(s)) => Some(s.level),
            _ => beam(model, d.ids[0]).map(|b| b.level),
        };
        let n = d.pieces() as f64;
        for b in &d.bars {
            let m = b.metres() * n;
            match sums.iter_mut().find(|s| s.0 == level && s.1 == b.phi) {
                Some(s) => s.2 += m,
                None => sums.push((level, b.phi, m, d.ids[0])),
            }
        }
    }
    sums.sort_by(|a, b| a.1.total_cmp(&b.1));
    sums.into_iter()
        .map(|(level, phi, m, element)| {
            let kg = m * creabim_core::rebar::kg_per_m(phi);
            let label = creabim_core::words::tr("Reinforcing bars {steel} Ø{d} – {m} m, {kg} kg")
                .replace("{steel}", creabim_core::rebar::STEEL)
                .replace("{d}", &format!("{}", phi.round() as i64))
                .replace("{m}", &comma(m, 2))
                .replace("{kg}", &comma(kg, 2));
            creabim_core::takeoff::Line {
                element,
                category: "Reinforcement",
                level,
                material: None,
                layer: None,
                thickness: phi / 1000.0,
                quantity: creabim_core::takeoff::Quantity {
                    length: m,
                    ..Default::default()
                },
                perimeter: 0.0,
                label: Some(label),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(role: Role, phi: f64, shape: Shape, count: usize) -> Bar {
        Bar {
            role,
            phi,
            shape,
            count,
            spacing: None,
            zones: vec![],
            at: None,
        }
    }

    #[test]
    fn a_list_column_weighs_its_metres_at_the_rounded_kilograms_a_metre() {
        let row = |number: usize, metres: f64| ListRow {
            number,
            phi: 8.0,
            length: Some(1.0),
            count: 1,
            metres,
        };
        // George's sample: R8 550 m at 0,395 kg/m
        let (m, per, kg) = column_totals(&[row(1, 500.0), row(2, 50.0)], 8.0);
        assert_eq!((m, per), (550.0, 0.395));
        assert!((kg - 217.25).abs() < 1e-9, "{kg}");
        assert_eq!(column_totals(&[row(1, 5.0)], 10.0).0, 0.0);
    }

    #[test]
    fn a_ring_positions_runs_are_one_mark_its_metres_summed() {
        let run = |m: f64| Shape::Run {
            metres: m,
            lap: 580.0,
        };
        let a = vec![
            bar(Role::Bottom, 8.0, run(10.0), 2),
            bar(Role::Top, 8.0, run(10.0), 2),
        ];
        let b = vec![
            bar(Role::Bottom, 8.0, run(5.0), 2),
            bar(Role::Top, 8.0, run(5.0), 2),
        ];
        let m = merged(&[&a, &b]);
        assert_eq!(m.len(), 1, "{m:?}");
        // 4 bars × 15 m
        assert!((m[0].metres() - 60.0).abs() < 1e-9, "{}", m[0].metres());
    }

    /// Thicker bars typed on one piece of a ring beam run along it only:
    /// neither they nor the others count over the whole length.
    #[test]
    fn a_piece_with_other_bars_does_not_double_the_ring_beams_steel() {
        let run = |m: f64| Shape::Run {
            metres: m,
            lap: 0.0,
        };
        let piece = |phi: f64, n: usize, m: f64| ElementBars {
            id: ElementId::new(),
            name: String::new(),
            bars: vec![bar(Role::Bottom, phi, run(m), n)],
            manual: false,
            short: vec![],
            laps: vec![],
            mandrel: None,
            along: None,
            cover: None,
        };
        let (a, b) = (piece(8.0, 4, 6.0), piece(12.0, 6, 3.0));
        let out = ring_bars(&[(&a, 6.0), (&b, 3.0)], 9.0);
        let metres = |phi: f64| out.iter().find(|x| x.phi == phi).unwrap().metres();
        assert!((metres(8.0) - 24.0).abs() < 1e-9, "{out:?}");
        assert!((metres(12.0) - 18.0).abs() < 1e-9, "{out:?}");
    }

    #[test]
    fn the_same_bar_in_two_roles_stays_two_rows() {
        let s = Shape::Straight { length: 4900.0 };
        let a = vec![
            bar(Role::Top, 12.0, s, 2),
            bar(Role::Distribution, 12.0, s, 2),
        ];
        let m = merged(&[&a]);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].key(), m[1].key());
    }

    #[test]
    fn levels_are_written_as_the_sample() {
        assert_eq!(level_text(2.75), "+2,750");
        assert_eq!(level_text(-0.15), "-0,150");
    }
}
