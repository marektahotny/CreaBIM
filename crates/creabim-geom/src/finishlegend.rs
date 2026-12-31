//! The legend of the surface finishes of the elevations (legenda
//! povrchových úprav, George 2026-12-24): what the elevations beside it
//! show of the building's outside – renders, the plinth, the roofing,
//! windows' and doors' frames, sheet metal, railings – each with a number
//! in a circle, a patch of its colour and its words, and the same number
//! on that surface in the elevations. Everything is read from the model:
//! a surface is listed as it is seen, in the words of its material.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use creabim_core::words::tr;
use creabim_core::{ElementId, ElementKind, Model, OpeningKind, ScheduleCategory, View, ViewKind};
use glam::{DVec2, DVec3};

use crate::joinerylist::wrap;
use crate::paper::Anchor;
use crate::plan::{Pen, PlanItem, PlanView};
use crate::scene::SceneItem;
use crate::section::SectionFrame;

const HEAD: f64 = 3.2;
const TEXT: f64 = 2.2;
const LINE: f64 = 3.6;
/// A patch of colour: its width and height, mm.
const PATCH: DVec2 = DVec2::new(14.0, 7.0);
/// Where the patch starts, past the number's circle, mm.
const PATCH_AT: f64 = 8.0;
const INDENT: f64 = 26.0;
const WIDTH: f64 = 120.0;
/// The number and sample's and the words' columns by default, mm.
pub const COLUMNS: (f64, f64) = (INDENT, WIDTH - INDENT);

/// The most cells along a side of an elevation's image, and the smallest
/// cell, m: enough to tell a gutter from the wall behind it.
const CELLS: f64 = 1400.0;
const SMALLEST: f64 = 0.01;
/// The least of a finish seen in the elevations for the legend to list
/// it, m²: less is the edge of a layer, not a surface.
const LEAST: f64 = 0.05;
/// Half the width, in cells, a surface has somewhere to be one.
const THIN: f64 = 1.5;

/// A finish the elevations show.
#[derive(Clone, Debug, PartialEq)]
pub struct Finish {
    /// What it is known by in [`View::finishes_off`] and
    /// [`View::row_texts`], and through [`mark_number`] in
    /// [`View::label_moves`].
    pub key: String,
    /// Its words by the model, without the designer's own.
    pub words: String,
    pub rgb: [f32; 3],
    /// Its place in the legend: walls, other constructions, roofs,
    /// windows and doors, sheet metal, railings.
    group: u8,
}

/// An elevation's seen surfaces, a cell each.
struct Seen {
    lo: DVec2,
    px: f64,
    w: usize,
    h: usize,
    /// Which of `finishes` each cell shows, or [`AIR`], [`OTHER`].
    cells: Vec<u16>,
    finishes: Vec<Finish>,
    /// How much of each is seen, m².
    area: Vec<f64>,
    /// How far each cell is from the nearest one showing something else,
    /// cells.
    clear: Vec<f32>,
}

const AIR: u16 = u16::MAX;
/// Something the legend does not list: the ground, glass, a device.
const OTHER: u16 = u16::MAX - 1;

fn view_of(model: &Model, id: ElementId) -> Option<&View> {
    match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => Some(v),
        _ => None,
    }
}

/// Is it an architect's elevation (not a detail, a trade's or the
/// statics')?
pub fn is_elevation(v: &View) -> bool {
    v.callout.is_none()
        && v.trade.is_none()
        && !v.coordination
        && !v.structural
        && matches!(v.kind, ViewKind::Section { cut: false, .. })
}

/// Is it a legend of surface finishes?
pub fn is_legend(v: &View) -> bool {
    matches!(
        v.kind,
        ViewKind::Schedule {
            category: ScheduleCategory::FinishLegend,
            ..
        }
    )
}

/// The sheets `view` is placed on.
fn sheets_of(model: &Model, view: ElementId) -> Vec<ElementId> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Viewport(vp) if vp.view == view => Some(vp.sheet),
            _ => None,
        })
        .collect()
}

/// The elevations the legend `view` lists the finishes of: those on the
/// sheets it is placed on; every architect's elevation when it stands on
/// none (or beside none).
pub fn elevations_of(model: &Model, view: ElementId) -> Vec<ElementId> {
    let sheets = sheets_of(model, view);
    let mut out: Vec<ElementId> = vec![];
    for e in model.iter() {
        if let ElementKind::Viewport(vp) = &e.kind {
            if sheets.contains(&vp.sheet)
                && !out.contains(&vp.view)
                && view_of(model, vp.view).is_some_and(is_elevation)
            {
                out.push(vp.view);
            }
        }
    }
    if out.is_empty() {
        out = model
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::View(v) if is_elevation(v)))
            .map(|e| e.id)
            .collect();
    }
    out
}

/// The legend whose numbers the elevation `view` carries: the one on a
/// sheet with it; none, and no numbers, where no legend explains them.
pub fn legend_beside(model: &Model, view: ElementId) -> Option<ElementId> {
    let sheets = sheets_of(model, view);
    model.iter().find_map(|e| match &e.kind {
        ElementKind::Viewport(vp)
            if sheets.contains(&vp.sheet) && view_of(model, vp.view).is_some_and(is_legend) =>
        {
            Some(vp.view)
        }
        _ => None,
    })
}

/// The number a finish's mark is kept under in [`View::label_moves`]:
/// its key's FNV hash, the same in every run.
pub fn mark_number(key: &str) -> u32 {
    key.bytes()
        .fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// A material's words: its name. Its description names its maker and
/// product, which a drawing for public procurement must not (George
/// 2026-12-15).
fn material_words(model: &Model, id: ElementId) -> Option<(String, [f32; 3])> {
    let e = model.get(id)?;
    let ElementKind::Material(m) = &e.kind else {
        return None;
    };
    Some((tr(e.name.trim()), m.color))
}

/// Is the layer inside its element's build-up, no surface of the
/// building: neither a finish, nor the outermost (a flat roof's foil), nor
/// what carries, bare on the inner side (a roof's boarding)?
fn inside(model: &Model, e: &creabim_core::Element, l: &crate::scene::LayerPart) -> bool {
    use creabim_core::LayerFunction as F;
    creabim_core::assembly_of(model, e).is_some_and(|(_, a)| match l.function {
        F::Finish => false,
        F::Structure => l.index != 0 && l.index + 1 != a.layers.len(),
        _ => l.index != 0,
    })
}

/// The finish a piece of the scene shows; none for what the legend does
/// not list (the ground, glass, devices, pipes, furniture).
fn finish_of(model: &Model, i: &SceneItem) -> Option<Finish> {
    if i.finish.is_some() {
        return None;
    }
    let e = model.get(i.id)?;
    // an opening's or a railing's: "Window frames: anthracite"
    let of_part = |part: &str, words: String, group: u8| Finish {
        key: format!("{part}:{words}"),
        words: if words.trim().is_empty() {
            tr(part)
        } else {
            format!("{}: {}", tr(part), words.trim())
        },
        rgb: i.color,
        group,
    };
    match &e.kind {
        ElementKind::Opening(o) => {
            let part = match o.kind {
                OpeningKind::Window => "Window frames",
                OpeningKind::Door if o.is_garage() => "Garage doors",
                OpeningKind::Door => "Doors",
                OpeningKind::Hole | OpeningKind::Niche => return None,
            };
            let mut words = crate::joinerylist::finish_words(model, e.id, o);
            // a door of no material of its own: what its leaf is made of
            if words.is_empty() && !o.is_garage() {
                words = o
                    .door
                    .as_ref()
                    .map(|d| tr(d.leaf.label()).to_lowercase())
                    .unwrap_or_default();
            }
            Some(of_part(part, words, 3))
        }
        ElementKind::RoofWindow(w) => Some(of_part(
            "Roof windows",
            crate::joinerylist::roof_finish_words(model, e.id, w),
            3,
        )),
        ElementKind::Flashing(f) => {
            // a capping's XPS and board under it are no finish
            if i.layer.is_some() {
                return None;
            }
            let words = [f.material.trim(), f.finish.trim()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .map(tr)
                .collect::<Vec<_>>()
                .join(", ");
            Some(of_part("Sheet-metal items", words, 4))
        }
        ElementKind::Railing(r) => {
            let words = creabim_core::material_of(model, e)
                .and_then(|(m, _)| material_words(model, m.id))
                .map(|(w, _)| w)
                .or_else(|| r.metal.map(|m| tr(m.label())))
                .unwrap_or_default();
            Some(of_part("Railings", words, 5))
        }
        ElementKind::Wall(_)
        | ElementKind::Slab(_)
        | ElementKind::Roof(_)
        | ElementKind::Column(_)
        | ElementKind::Beam(_)
        | ElementKind::Footing(_)
        | ElementKind::RetainingWall(_)
        | ElementKind::Soffit(_)
        | ElementKind::Ceiling(_)
        | ElementKind::Stair(_)
        | ElementKind::Part(_)
        | ElementKind::FreeMesh(_) => {
            let group = match e.kind {
                ElementKind::Wall(_) => 0,
                ElementKind::Roof(_) => 2,
                _ => 1,
            };
            let own = match i.layer {
                // hangers and bolts, no surface of the building
                Some(l) if l.index == usize::MAX => return None,
                // the edge of a build-up seen at the eaves or a corner
                // (a foil, the insulation): inside it, no finish
                Some(l) if inside(model, e, &l) => return None,
                Some(l) => l.material,
                None => creabim_core::material_of(model, e).map(|(m, _)| m.id),
            };
            match own.and_then(|m| Some((m, material_words(model, m)?))) {
                Some((_, (words, rgb))) => Some(Finish {
                    // two materials of the same words are one finish
                    key: words.clone(),
                    words,
                    rgb,
                    group,
                }),
                // seen, but of nothing the model names: said so, not
                // left out without a word
                None => Some(Finish {
                    key: "Surface of no material".into(),
                    words: tr("Surface of no material"),
                    rgb: i.color,
                    group: 6,
                }),
            }
        }
        _ => None,
    }
}

type Kept = ((u64, ElementId), Option<Arc<Seen>>);
/// The elevations looked at lately, by the model's drawing revision.
static SEEN: Mutex<Vec<Kept>> = Mutex::new(Vec::new());
const SEEN_KEPT: usize = 12;

/// The surfaces the elevation `view` shows, worked out once a revision.
fn seen(model: &Model, view: ElementId) -> Option<Arc<Seen>> {
    let key = (model.drawing_revision(), view);
    if key.0 != 0 {
        let cache = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, s)) = cache.iter().find(|(k, _)| *k == key) {
            return s.clone();
        }
    }
    let s = look_at(model, view).map(Arc::new);
    if key.0 != 0 {
        let mut cache = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        cache.retain(|(k, _)| *k != key);
        if cache.len() >= SEEN_KEPT {
            cache.remove(0);
        }
        cache.push((key, s.clone()));
    }
    s
}

/// The ground's height over the points of an elevation, looked up on a
/// coarse grid: what lies under it is not seen, though an elevation in
/// front of the cut ground draws it.
struct Ground<'a> {
    model: &'a Model,
    top: f64,
    known: HashMap<(i64, i64), Option<f64>>,
}

impl<'a> Ground<'a> {
    fn new(model: &'a Model, scene: &[&SceneItem]) -> Self {
        let top = scene
            .iter()
            .filter(|i| crate::sitefoot::is_terrain(model, i.id))
            .filter_map(|i| i.mesh.bounds())
            .map(|(_, hi)| hi.z as f64)
            .fold(f64::NEG_INFINITY, f64::max);
        Self {
            model,
            top,
            known: HashMap::new(),
        }
    }

    fn covers(&mut self, p: DVec3) -> bool {
        const STEP: f64 = 0.25;
        if p.z >= self.top {
            return false;
        }
        let k = ((p.x / STEP).round() as i64, (p.y / STEP).round() as i64);
        let model = self.model;
        self.known
            .entry(k)
            .or_insert_with(|| {
                let at = DVec2::new(k.0 as f64, k.1 as f64) * STEP;
                creabim_core::chimneycheck::terrain_at(model, at)
            })
            .is_some_and(|z| p.z < z - 0.02)
    }
}

fn look_at(model: &Model, view: ElementId) -> Option<Seen> {
    let v = view_of(model, view)?;
    let resolved = creabim_core::styles::resolved(model, v);
    let v = resolved.as_ref();
    let ViewKind::Section {
        start, end, depth, ..
    } = v.kind
    else {
        return None;
    };
    // the model as the view draws it: its stage of a renovation, without
    // what it hides
    let (hidden, _) = creabim_core::visibility::ViewHidden::split(model, v);
    let staged;
    let model = match v.reno {
        Some(stage) => {
            staged = creabim_core::reno::staged(model, stage);
            &staged
        }
        None => model,
    };
    let shared = crate::scene::shared_scene(model);
    let scene: Vec<&SceneItem> = shared
        .iter()
        .filter(|i| {
            !i.ghost
                && !i.is_lining()
                && !hidden.contains(&i.id)
                && !creabim_core::viewmodes::belongs_id(model, i.id)
                    .off_building_drawing(v.fire_zones)
                && !crate::elplan::is_wiring_device(model, i.id)
        })
        .collect();
    let frame = SectionFrame::new(start, end, depth);
    if frame.length < 1e-6 || scene.is_empty() {
        return None;
    }
    let mut finishes: Vec<Finish> = vec![];
    let of_item: Vec<u16> = scene
        .iter()
        .map(|i| match finish_of(model, i) {
            Some(f) => match finishes.iter().position(|x| x.key == f.key) {
                Some(k) => k as u16,
                None => {
                    finishes.push(f);
                    (finishes.len() - 1) as u16
                }
            },
            None => OTHER,
        })
        .collect();
    let mut ground = Ground::new(model, &scene);
    let mut grid: Option<Seen> = None;
    for (from, to, aside) in v.line.stretches(frame.length) {
        let frame = SectionFrame {
            origin: frame.origin + frame.look * aside,
            ..frame
        };
        let project = |p: DVec3| frame.project(p);
        let faces = crate::section::project_faces(&scene, &project, depth);
        let g = grid.get_or_insert_with(|| {
            let (lo, hi) = crate::section::extents(&faces, Some((0.0, frame.length)));
            let lo = lo.max(DVec2::new(f64::MIN, v.heights.bottom.unwrap_or(f64::MIN)));
            let hi = hi
                .min(DVec2::new(f64::MAX, v.heights.top.unwrap_or(f64::MAX)))
                .max(lo + DVec2::splat(SMALLEST));
            let size = hi - lo;
            let px = (size.max_element() / CELLS).max(SMALLEST);
            let (w, h) = (
                (size.x / px).ceil() as usize + 1,
                (size.y / px).ceil() as usize + 1,
            );
            Seen {
                lo,
                px,
                w,
                h,
                cells: vec![AIR; w * h],
                finishes: vec![],
                area: vec![],
                clear: vec![],
            }
        });
        let (lo, px, w, h) = (g.lo, g.px, g.w, g.h);
        let mut tris: Vec<[DVec3; 3]> = vec![];
        let mut whose: Vec<u32> = vec![];
        for (k, (_, _, ts)) in faces.iter().enumerate() {
            for t in ts {
                tris.push(t.map(|p| DVec3::new((p.x - lo.x) / px, (p.y - lo.y) / px, p.z)));
                whose.push(k as u32);
            }
        }
        let nearest = crate::sunshade::raster(&tris, w, h);
        let column = |x: f64| (((x - lo.x) / px).round().max(0.0) as usize).min(w);
        for y in 0..h {
            for x in column(from)..column(to) {
                let c = y * w + x;
                let t = nearest[c];
                if t == crate::sunshade::EMPTY {
                    continue;
                }
                let mut f = of_item[whose[t as usize] as usize];
                if f != OTHER {
                    // where the ray of the cell meets its triangle
                    let [a, b, d] = tris[t as usize];
                    let n = (b - a).cross(d - a);
                    let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
                    let z = if n.z.abs() < 1e-12 {
                        a.z
                    } else {
                        a.z - (n.x * (cx - a.x) + n.y * (cy - a.y)) / n.z
                    };
                    let p = frame.origin
                        + frame.along * (lo.x + cx * px)
                        + frame.look * z.clamp(0.0, depth);
                    if ground.covers(p.extend(lo.y + cy * px)) {
                        f = OTHER;
                    }
                }
                g.cells[c] = f;
            }
        }
    }
    let mut g = grid?;
    g.area = vec![0.0; finishes.len()];
    for c in &g.cells {
        if let Some(a) = g.area.get_mut(*c as usize) {
            *a += g.px * g.px;
        }
    }
    g.finishes = finishes;
    g.clear = clearance(&g.cells, g.w, g.h);
    Some(g)
}

/// How far each cell is from the nearest one with another value, cells
/// (a chamfer distance, exact to a few hundredths).
fn clearance(cells: &[u16], w: usize, h: usize) -> Vec<f32> {
    const SIDE: f32 = 1.0;
    const CORNER: f32 = std::f32::consts::SQRT_2;
    let mut d = vec![f32::MAX; cells.len()];
    let pass = |d: &mut [f32], x: usize, y: usize, sides: [(isize, isize, f32); 4]| {
        let c = y * w + x;
        let mut best = d[c];
        for (dx, dy, step) in sides {
            let (nx, ny) = (x as isize + dx, y as isize + dy);
            if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                // past the image there is only air
                if cells[c] != AIR {
                    best = best.min(step / 2.0);
                }
                continue;
            }
            let n = ny as usize * w + nx as usize;
            best = best.min(if cells[n] != cells[c] {
                step / 2.0
            } else {
                d[n] + step
            });
        }
        d[c] = best;
    };
    for y in 0..h {
        for x in 0..w {
            pass(
                &mut d,
                x,
                y,
                [
                    (-1, 0, SIDE),
                    (0, -1, SIDE),
                    (-1, -1, CORNER),
                    (1, -1, CORNER),
                ],
            );
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            pass(
                &mut d,
                x,
                y,
                [(1, 0, SIDE), (0, 1, SIDE), (1, 1, CORNER), (-1, 1, CORNER)],
            );
        }
    }
    d
}

/// The finishes the legend `view` can list, in its order: all its
/// elevations show, before any is left out.
pub fn candidates(model: &Model, view: ElementId) -> Vec<Finish> {
    let mut all: Vec<(Finish, f64)> = vec![];
    for id in elevations_of(model, view) {
        let Some(s) = seen(model, id) else { continue };
        let mut wide = vec![0.0f32; s.finishes.len()];
        for (c, d) in s.cells.iter().zip(&s.clear) {
            if let Some(x) = wide.get_mut(*c as usize) {
                *x = x.max(*d);
            }
        }
        for (k, f) in s.finishes.iter().enumerate() {
            if (wide[k] as f64) < THIN {
                continue;
            }
            match all.iter_mut().find(|(x, _)| x.key == f.key) {
                Some((x, a)) => {
                    x.group = x.group.min(f.group);
                    *a += s.area[k];
                }
                None => all.push((f.clone(), s.area[k])),
            }
        }
    }
    all.retain(|(_, a)| *a >= LEAST);
    // by what it is on, then by its words: a number stays with its
    // finish when a wall grows
    all.sort_by(|(a, _), (b, _)| (a.group, &a.words).cmp(&(b.group, &b.words)));
    all.into_iter().map(|(f, _)| f).collect()
}

/// The rows of the legend `view`: each finish with its words, the
/// designer's own where given. Its number is its place, from 1.
pub fn rows(model: &Model, view: ElementId) -> Vec<Finish> {
    let v = view_of(model, view);
    let mut all = candidates(model, view);
    if let Some(v) = v {
        all.retain(|f| !v.finishes_off.contains(&f.key));
        for f in &mut all {
            if let Some(own) = v.row_texts.get(&f.key).filter(|t| !t.trim().is_empty()) {
                f.words = own.trim().to_string();
            }
        }
    }
    all
}

/// The legend `view` as a table, for its pane and the lists written out:
/// the numbers and the finishes, every elevation's for no view.
pub fn schedule(model: &Model, view: Option<ElementId>) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row, Schedule};
    let id = view.unwrap_or(ElementId::NIL);
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let rows: Vec<Row> = rows(model, id)
        .into_iter()
        .enumerate()
        .map(|(i, f)| Row {
            id,
            cells: vec![(i + 1).to_string(), f.words],
            group: false,
        })
        .collect();
    Schedule {
        category: ScheduleCategory::FinishLegend,
        columns: vec![col("No.", 14.0, true), col("Surface finish", 100.0, false)],
        listed: rows.len(),
        rows,
        totals: vec![],
        above_totals: vec![],
    }
}

/// How a finish's number is drawn in an elevation and the legend: in a
/// circle, a dot at its leader's end.
fn number_look(model: &Model) -> crate::annotation::TextLook {
    let mut look = crate::annotate::look_of(model, None, None);
    look.size = 2.5;
    look.rgb = None;
    look.bold = false;
    look.italic = false;
    look.shape = creabim_core::TagShape::Circle;
    look.leader_end = Some(creabim_core::Terminator::Dot);
    look.end_size = 1.2;
    look
}

/// The marks of the finishes in the elevation `view` at `mm` drawing
/// units a paper millimetre: a number in a circle on the widest piece of
/// each finish the legend beside it lists, or, where it does not fit
/// there, beside it on a leader; clear of `drawn`'s texts and of each
/// other. One dragged ([`View::label_moves`]) stays where it was put.
pub fn marks(model: &Model, view: ElementId, mm: f64, drawn: &[PlanItem]) -> Vec<PlanItem> {
    let Some(v) = view_of(model, view).filter(|v| is_elevation(v) && !v.finish_marks_off) else {
        return vec![];
    };
    let Some(legend) = legend_beside(model, view) else {
        return vec![];
    };
    let Some(s) = seen(model, view) else {
        return vec![];
    };
    let look = number_look(model);
    // the circle's radius with a little paper round it
    let round = |text: &str| {
        crate::annotate::tag_geometry(DVec2::ZERO, DVec2::ZERO, None, text, true, &look, mm)
            .outline
            .iter()
            .map(|p| p.length())
            .fold(0.0, f64::max)
            + 0.6 * mm
    };
    let mut taken: Vec<(DVec2, DVec2)> = drawn
        .iter()
        .filter(|it| {
            matches!(
                it,
                PlanItem::Tag { .. } | PlanItem::Annotation { .. } | PlanItem::Text { .. }
            )
        })
        .filter_map(|it| {
            let pts = it.extent();
            let first = *pts.first()?;
            Some(
                pts.iter()
                    .fold((first, first), |(a, b), p| (a.min(*p), b.max(*p))),
            )
        })
        .collect();
    let at = |c: usize| s.lo + DVec2::new((c % s.w) as f64 + 0.5, (c / s.w) as f64 + 0.5) * s.px;
    // the clearance at a point; all of it past the image, in the air
    let clear_at = |p: DVec2| {
        let q = (p - s.lo) / s.px;
        if q.x < 0.0 || q.y < 0.0 || q.x >= s.w as f64 || q.y >= s.h as f64 {
            return f64::INFINITY;
        }
        s.clear[q.y as usize * s.w + q.x as usize] as f64 * s.px
    };
    let mut out = vec![];
    for (i, f) in rows(model, legend).iter().enumerate() {
        let Some(k) = s.finishes.iter().position(|x| x.key == f.key) else {
            continue;
        };
        if v.finishes_off.contains(&f.key) {
            continue;
        }
        let text = (i + 1).to_string();
        let r = round(&text);
        let free = |p: DVec2, taken: &[(DVec2, DVec2)]| {
            taken.iter().all(|(a, b)| p.distance(p.clamp(*a, *b)) > r)
        };
        // the middle of its widest piece, and the widest one free
        let (mut widest, mut open) = ((0.0f32, None), (0.0f32, None));
        for (c, d) in s.cells.iter().zip(&s.clear).enumerate() {
            if *d.0 as usize != k {
                continue;
            }
            let d = *d.1;
            if d > widest.0 {
                widest = (d, Some(c));
            }
            if d > open.0 && d as f64 * s.px >= r && free(at(c), &taken) {
                open = (d, Some(c));
            }
        }
        let Some(on) = widest.1.filter(|_| widest.0 as f64 >= THIN) else {
            continue;
        };
        let (anchor, home) = match open.1 {
            Some(c) => (at(c), at(c)),
            None => {
                let on = at(on);
                // up first, over the building; down past the ground line
                // only where nothing else is free
                let look_for = |from: i32, to: i32| {
                    (1..=24).find_map(|ring| {
                        let far = r * (1.0 + 0.5 * ring as f64);
                        (from..to)
                            .map(|a| {
                                let a = 45.0 + a as f64 * 15.0;
                                on + DVec2::from_angle(a.to_radians()) * far
                            })
                            .find(|p| clear_at(*p) >= r && free(*p, &taken))
                    })
                };
                let beside = look_for(-2, 9).or_else(|| look_for(9, 22));
                (on, beside.unwrap_or(on))
            }
        };
        let n = mark_number(&f.key);
        let by = v
            .label_moves
            .iter()
            .find(|m| m.of == view && m.n == n)
            .map_or(DVec2::ZERO, |m| m.by);
        let c = home + by * mm;
        taken.push((c - DVec2::splat(r), c + DVec2::splat(r)));
        out.push(PlanItem::Tag {
            id: view,
            anchor,
            at: c,
            elbow: None,
            text,
            round: true,
            look,
        });
    }
    out
}

/// The finish whose mark in the elevation `view`, drawn as `items`, is
/// at `p`: its key.
pub fn mark_at(
    model: &Model,
    view: ElementId,
    items: &[PlanItem],
    p: DVec2,
    mm: f64,
) -> Option<String> {
    let n = items.iter().rev().find_map(|it| match it {
        PlanItem::Tag { id, at, text, .. } if *id == view && at.distance(p) < 3.0 * mm => {
            text.parse::<usize>().ok()
        }
        _ => None,
    })?;
    let legend = legend_beside(model, view)?;
    Some(rows(model, legend).get(n.checked_sub(1)?)?.key.clone())
}

/// The legend as a drawing in paper millimetres, its top left corner at
/// the origin.
pub fn drawing(view: ElementId, title: &str, model: &Model) -> PlanView {
    use creabim_core::graphics::DrawingStyle as S;
    let (ind, tw) = crate::schedule::legend_columns(model, view, COLUMNS.0, COLUMNS.1);
    let mut items = vec![];
    let text = |items: &mut Vec<PlanItem>, at: DVec2, t: &str, size: f64| {
        items.push(PlanItem::Text {
            id: view,
            at,
            text: t.to_string(),
            size,
            align: Anchor::Start,
            mm: 1.0,
            rgb: None,
            bold: false,
        })
    };
    text(
        &mut items,
        DVec2::new(0.0, 5.0 - HEAD / 2.0),
        &title.to_uppercase(),
        HEAD + 0.8,
    );
    // the colours as the elevations wash them, else the materials' own
    let wash = elevations_of(model, view)
        .first()
        .and_then(|e| view_of(model, *e))
        .map_or(0.0, |v| {
            match creabim_core::styles::resolved(model, v)
                .graphics
                .drawing_style
            {
                S::MaterialColour | S::ColourHatch => 0.25,
                S::ColourWash => 0.55,
                _ => 0.0,
            }
        });
    let look = number_look(model);
    let rows = rows(model, view);
    let mut y = 0.0;
    for (i, r) in rows.iter().enumerate() {
        let lines = wrap(&r.words, tw, TEXT);
        let h = PATCH.y.max(lines.len() as f64 * LINE);
        let mid = y - h / 2.0;
        let c = DVec2::new(3.0, mid);
        items.push(PlanItem::Tag {
            id: view,
            anchor: c,
            at: c,
            elbow: None,
            text: (i + 1).to_string(),
            round: true,
            look,
        });
        let (lo, hi) = (
            DVec2::new(PATCH_AT, mid - PATCH.y / 2.0),
            DVec2::new(PATCH_AT + PATCH.x, mid + PATCH.y / 2.0),
        );
        let patch = vec![lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)];
        for k in 0..4 {
            items.push(PlanItem::Line {
                id: view,
                pen: Pen::Symbol,
                a: patch[k],
                b: patch[(k + 1) % 4],
            });
        }
        items.push(PlanItem::Shade {
            id: view,
            points: patch,
            rgb: r.rgb.map(|v| v + (1.0 - v) * wash),
        });
        let mut ty = mid + (lines.len() as f64 - 1.0) * LINE / 2.0;
        for l in &lines {
            text(&mut items, DVec2::new(ind, ty), l, TEXT);
            ty -= LINE;
        }
        y -= h + 3.0;
    }
    if rows.is_empty() {
        text(
            &mut items,
            DVec2::new(0.0, y - LINE / 2.0),
            &tr("The elevations show no surfaces of the building yet."),
            TEXT,
        );
    }
    PlanView { items }
}

/// The legend for a project drawn before it was made (George 2026-12-24:
/// "chýba nám vo výkresoch pohľadov legenda povrchových úprav"): where
/// there is none yet, one made and laid on each sheet of the architect's
/// elevations, in a free spot. Once made, it is the designer's to move or
/// take off a sheet; it is never laid again.
pub fn elevation_sheet_legends(model: &Model) -> Option<creabim_core::Transaction> {
    use creabim_core::{Element, Transaction};
    if model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::View(v) if is_legend(v)))
    {
        return None;
    }
    let mut sheets: Vec<ElementId> = vec![];
    for e in model.iter() {
        if let ElementKind::Viewport(vp) = &e.kind {
            if view_of(model, vp.view).is_some_and(is_elevation) && !sheets.contains(&vp.sheet) {
                sheets.push(vp.sheet);
            }
        }
    }
    if sheets.is_empty() {
        return None;
    }
    let mut m = model.clone();
    let legend = Element::new(
        tr("Legend of surface finishes"),
        ElementKind::View(View::schedule(ScheduleCategory::FinishLegend)),
    );
    let id = legend.id;
    let mut tx = Transaction::new("Legend of surface finishes").insert(legend.clone());
    Transaction::new("one").insert(legend).apply(&mut m).ok()?;
    if rows(&m, id).is_empty() {
        return None;
    }
    for sheet in sheets {
        let mut at = crate::sheet::free_spot_in(&m, sheet, id);
        let mut grown = 0;
        // a full sheet grows by an A4 width at a time, up to three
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

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Sheet, Transaction};

    /// The starter house with its elevations on one sheet and their
    /// legend laid beside them.
    fn house() -> (Model, ElementId, Vec<ElementId>) {
        let mut m = creabim_core::starter::starter_house();
        let made = crate::docset::drawing_set(&m);
        if let Some((tx, _)) = made {
            tx.apply(&mut m).unwrap();
        }
        let legend = m
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::View(v) if is_legend(v)))
            .expect("the drawing set makes the legend")
            .id;
        let elevations = elevations_of(&m, legend);
        (m, legend, elevations)
    }

    fn set_view(m: &mut Model, id: ElementId, f: impl FnOnce(&mut View)) {
        let old = m.get(id).unwrap().clone();
        let mut now = old.clone();
        if let ElementKind::View(v) = &mut now.kind {
            f(v);
        }
        Transaction::new("t").replace(old, now).apply(m).unwrap();
    }

    fn numbers(m: &Model, view: ElementId) -> Vec<(usize, DVec2)> {
        crate::section::view_drawing(m, view)
            .unwrap()
            .items
            .iter()
            .filter_map(|it| match it {
                PlanItem::Tag { id, at, text, .. } if *id == view => {
                    Some((text.parse().unwrap(), *at))
                }
                _ => None,
            })
            .collect()
    }

    /// Every number in the elevations is a row of the legend, and every
    /// row is numbered in some elevation.
    #[test]
    fn the_elevations_carry_the_legends_numbers() {
        let (m, legend, elevations) = house();
        let rows = rows(&m, legend);
        assert!(rows.len() > 2, "{rows:?}");
        assert_eq!(elevations.len(), 4);
        let mut seen: Vec<usize> = elevations
            .iter()
            .flat_map(|e| numbers(&m, *e))
            .map(|(n, _)| n)
            .collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen, (1..=rows.len()).collect::<Vec<_>>());
        // drawn, a row a number
        let d = crate::section::view_drawing(&m, legend).unwrap();
        let drawn = d
            .items
            .iter()
            .filter(|it| matches!(it, PlanItem::Tag { .. }))
            .count();
        assert_eq!(drawn, rows.len());
    }

    /// Without a legend on its sheet an elevation is drawn as before.
    #[test]
    fn no_legend_no_numbers() {
        let (mut m, legend, elevations) = house();
        let vp: Vec<_> = m
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Viewport(v) if v.view == legend))
            .map(|e| e.id)
            .collect();
        Transaction::new("t")
            .remove_all_cascade(&m, &vp)
            .apply(&mut m)
            .unwrap();
        for e in elevations {
            assert!(numbers(&m, e).is_empty());
        }
    }

    /// A row left out of the legend loses its number and the rest close
    /// up; the designer's words take the material's place; a number off
    /// in one elevation stays in the others; a dragged one moves.
    #[test]
    fn rows_words_and_numbers_are_the_designers() {
        let (mut m, legend, elevations) = house();
        let before = rows(&m, legend);
        let (off, own) = (before[0].key.clone(), before[1].key.clone());
        set_view(&mut m, legend, |v| {
            v.finishes_off.push(off.clone());
            v.row_texts.insert(own.clone(), "Own words".into());
        });
        let after = rows(&m, legend);
        assert_eq!(after.len(), before.len() - 1);
        assert_eq!(after[0].key, own);
        assert_eq!(after[0].words, "Own words");
        assert_eq!(candidates(&m, legend).len(), before.len());

        let e = elevations[0];
        let was = numbers(&m, e);
        let (n, at) = was[0];
        let key = after[n - 1].key.clone();
        let mm = view_of(&m, e).unwrap().scale / 1000.0;
        let by = DVec2::new(12.0, 30.0);
        set_view(&mut m, e, |v| {
            v.label_moves.push(creabim_core::LabelMove {
                of: e,
                n: mark_number(&key),
                by,
            })
        });
        let moved = numbers(&m, e).iter().find(|x| x.0 == n).unwrap().1;
        assert!(moved.distance(at + by * mm) < 1e-9);
        let d = crate::section::view_drawing(&m, e).unwrap();
        assert_eq!(mark_at(&m, e, &d.items, moved, mm), Some(key.clone()));
        set_view(&mut m, e, |v| v.finishes_off.push(key));
        assert!(numbers(&m, e).iter().all(|x| x.0 != n));
        set_view(&mut m, e, |v| v.finish_marks_off = true);
        assert!(numbers(&m, e).is_empty());
    }

    /// A project drawn before the legend was made gets it once, on the
    /// sheet of its elevations.
    #[test]
    fn an_older_project_gets_the_legend_once() {
        let mut m = creabim_core::starter::starter_house();
        assert!(!m
            .iter()
            .any(|e| matches!(&e.kind, ElementKind::View(v) if is_legend(v))));
        let elevation = m
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::View(v) if is_elevation(v)))
            .unwrap()
            .id;
        let sheet = creabim_core::Element::new(
            "Elevations",
            ElementKind::Sheet(Sheet::a("S01_ASR_009_POH", "A2")),
        );
        let s = sheet.id;
        Transaction::new("t").insert(sheet).apply(&mut m).unwrap();
        let at = crate::sheet::free_spot(&m, s, elevation);
        let vp = crate::sheet::new_viewport(&m, s, elevation, at);
        Transaction::new("t")
            .insert(creabim_core::Element::new(
                "Viewport",
                ElementKind::Viewport(vp),
            ))
            .apply(&mut m)
            .unwrap();
        elevation_sheet_legends(&m).unwrap().apply(&mut m).unwrap();
        assert!(legend_beside(&m, elevation).is_some());
        assert!(!numbers(&m, elevation).is_empty());
        assert!(elevation_sheet_legends(&m).is_none());
    }

    /// The clearance a number's circle is fitted by.
    #[test]
    fn clearance_is_the_distance_to_another_surface() {
        let (w, h) = (9, 9);
        let mut cells = vec![1u16; w * h];
        cells[0] = 2;
        let d = clearance(&cells, w, h);
        assert!((d[1] - 0.5).abs() < 1e-6);
        assert!((d[4 * w + 4] - 4.5).abs() < 1e-3);
        assert_eq!(d[0], 0.5);
    }
}
