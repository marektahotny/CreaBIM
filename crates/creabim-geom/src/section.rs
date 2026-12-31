//! Sections and elevations generated from the model's 3D geometry.
//!
//! A section slices every element's mesh with a vertical plane and fills the
//! cut outlines; everything beyond the plane is drawn as projected edges with
//! hidden lines removed. An elevation is the same drawing with nothing cut.
//!
//! Hidden-line removal uses a software depth buffer: all faces beyond the
//! cut plane are rasterised, then each feature edge is sampled along its
//! length and kept only where it is not behind a face.

use crate::plan::{Pen, PlanItem, PlanView};
use crate::SceneItem;
use creabim_core::{ElementId, ElementKind, Hatch, Model, ViewStyle};
use glam::{DVec2, DVec3, Vec3};
use std::collections::{HashMap, HashSet};

/// Drawing coordinates: `x` runs along the section line, `y` is height.
pub type Drawing = PlanView;

/// The view frame of a section line.
#[derive(Clone, Copy, Debug)]
pub struct SectionFrame {
    pub origin: DVec2,
    /// Unit vector along the section line.
    pub along: DVec2,
    /// Unit vector the viewer looks along (left of `along`).
    pub look: DVec2,
    pub length: f64,
    pub depth: f64,
}

impl SectionFrame {
    pub fn new(start: DVec2, end: DVec2, depth: f64) -> Self {
        let along = (end - start).normalize_or_zero();
        Self {
            origin: start,
            along,
            look: along.perp(),
            length: start.distance(end),
            depth,
        }
    }

    /// World point → (along, height, distance in front of the cut plane).
    pub fn project(&self, p: DVec3) -> DVec3 {
        let d = p.truncate() - self.origin;
        DVec3::new(d.dot(self.along), p.z, d.dot(self.look))
    }
}

/// A section (or, with `cut` off, an elevation). With `shaded`, surfaces
/// beyond the cut are shaded in their material colours under the linework.
pub fn section_view(
    model: &Model,
    start: DVec2,
    end: DVec2,
    depth: f64,
    cut: bool,
    shaded: bool,
) -> Drawing {
    section_view_at(model, start, end, depth, cut, shaded, 100.0)
}

/// [`section_view`] drawn for `scale` (100 for 1:100), which sizes the
/// level heads.
pub fn section_view_at(
    model: &Model,
    start: DVec2,
    end: DVec2,
    depth: f64,
    cut: bool,
    shaded: bool,
    scale: f64,
) -> Drawing {
    section_view_with(
        model,
        start,
        end,
        depth,
        cut,
        style_of(shaded),
        scale,
        false,
    )
}

fn style_of(shaded: bool) -> ViewStyle {
    if shaded {
        ViewStyle::Shaded
    } else {
        ViewStyle::HiddenLine
    }
}

/// [`section_view_at`] drawn in `style`, with `reveal` drawing what is
/// hidden inside other elements (a beam in a wall) dashed.
#[allow(clippy::too_many_arguments)]
pub fn section_view_with(
    model: &Model,
    start: DVec2,
    end: DVec2,
    depth: f64,
    cut: bool,
    style: ViewStyle,
    scale: f64,
    reveal: bool,
) -> Drawing {
    let scene = crate::scene::drawn_scene(model);
    section_view_in(model, &scene, start, end, depth, cut, style, scale, reveal)
}

/// [`section_view_with`] from a scene already built (the shared one,
/// less what the view hides).
#[allow(clippy::too_many_arguments)]
pub fn section_view_in(
    model: &Model,
    scene: &[SceneItem],
    start: DVec2,
    end: DVec2,
    depth: f64,
    cut: bool,
    style: ViewStyle,
    scale: f64,
    reveal: bool,
) -> Drawing {
    let whole = [(0.0, start.distance(end), 0.0)];
    section_view_jogged(
        model, scene, start, end, depth, cut, style, scale, reveal, &whole,
    )
}

/// [`section_view_in`] along a line that steps aside (a jogged section,
/// zalomený rez): each of `stretches` (from, to along the line, and how
/// far its cut plane stands to the side the view looks to) is cut and seen
/// from its own plane, and drawn side by side as one section.
#[allow(clippy::too_many_arguments)]
pub fn section_view_jogged<S: std::borrow::Borrow<SceneItem> + Sync>(
    model: &Model,
    scene: &[S],
    start: DVec2,
    end: DVec2,
    depth: f64,
    cut: bool,
    style: ViewStyle,
    scale: f64,
    reveal: bool,
    stretches: &[(f64, f64, f64)],
) -> Drawing {
    let revealed = reveal.then(|| revealable(model));
    section_view_revealing(
        model, scene, start, end, depth, cut, style, scale, revealed, None, reveal, stretches,
    )
}

/// [`section_view_jogged`] drawing dashed the edges of the `revealed`
/// elements hidden inside another, and of the `through` elements every
/// edge whatever hides it (a trade's pipes in a wall, behind a wall),
/// dashed where hidden; with `reveal` what the cut fills cover too.
#[allow(clippy::too_many_arguments)]
pub fn section_view_revealing<S: std::borrow::Borrow<SceneItem> + Sync>(
    model: &Model,
    scene: &[S],
    start: DVec2,
    end: DVec2,
    depth: f64,
    cut: bool,
    style: ViewStyle,
    scale: f64,
    revealed: Option<HashSet<ElementId>>,
    through: Option<HashSet<ElementId>>,
    reveal: bool,
    stretches: &[(f64, f64, f64)],
) -> Drawing {
    let frame = SectionFrame::new(start, end, depth);
    let mut items = Vec::new();
    // Cut fill, drawn over the projection; layered elements layer by layer.
    let mut layers = vec![];
    let mut fills = vec![];
    let mut seen_cut = vec![];
    for &(from, to, aside) in stretches {
        // this stretch's own cut plane
        let frame = SectionFrame {
            origin: frame.origin + frame.look * aside,
            ..frame
        };
        let project = |p: DVec3| frame.project(p);
        let (lines, image) = hidden_lines(
            model,
            scene,
            &project,
            frame.depth,
            Some((from, to)),
            style,
            revealed.as_ref(),
            through.as_ref(),
        );
        items.extend(image);
        items.extend(lines);
        items.extend(void_lines(model, &project, frame.depth, Some((from, to))));
        for s in scene {
            let s: &SceneItem = s.borrow();
            let mut loops = cut_loops(s, &frame);
            // a lift's shaft and car are hollow: what is in them stays open
            if matches!(model.get(s.id).map(|e| &e.kind), Some(ElementKind::Lift(_))) {
                loops = crate::lift::hollow(loops);
            }
            for loop_ in loops {
                let pts: Vec<DVec2> = loop_.iter().map(|p| DVec2::new(p.x, p.y)).collect();
                let (x0, x1) = (from - 1e-6, to + 1e-6);
                if pts.iter().all(|p| p.x < x0) || pts.iter().all(|p| p.x > x1) {
                    continue;
                }
                // what runs on past the stretch's ends (the ground, a long
                // slab, what the next stretch cuts elsewhere) is cut off
                // at them
                let pts = if pts.iter().any(|p| p.x < x0 || p.x > x1) {
                    clip_x(&clip_x(&pts, from, 1.0), to, -1.0)
                } else {
                    pts
                };
                if pts.len() < 3 {
                    continue;
                }
                // an elevation fills nothing: what its plane passes through
                // (the ground in front of the house) only gets its edge
                // against the air, heavy (George 2026-12-04)
                if !cut {
                    let ground =
                        matches!(model.get(s.id).map(|e| &e.kind), Some(ElementKind::Site(_)));
                    seen_cut.push((s.id, pts, ground, (from, to)));
                    continue;
                }
                match s.layer {
                    Some(layer) => layers.push(crate::plan::CutPiece {
                        id: s.id,
                        points: pts,
                        layer: Some(layer),
                    }),
                    None => fills.push(PlanItem::Polygon {
                        id: s.id,
                        pen: Pen::Cut,
                        points: pts,
                    }),
                }
            }
        }
    }
    items.extend(fills);
    items.extend(air_edges(&seen_cut));

    crate::plan::clean_up_pieces_in(model, &mut items, layers, true);
    crate::plan::drop_own_covered(model, &mut items);
    if reveal {
        crate::plan::reveal_covered(model, &mut items);
    }

    // Sketches between the cut plane and the far edge of the view
    for e in model.iter() {
        let ElementKind::Sketch(sk) = &e.kind else {
            continue;
        };
        let z = sk
            .level
            .and_then(|l| model.level(l))
            .map_or(0.0, |l| l.elevation);
        let lift = |p: DVec3| frame.project(p + DVec3::Z * z);
        let inside = sk.segments().iter().all(|(a, b)| {
            [lift(*a), lift(*b)]
                .iter()
                .all(|p| (-1e-6..=frame.depth + 1e-6).contains(&p.z))
        });
        if inside {
            items.extend(crate::plan::sketch_items(e.id, sk, &lift));
        }
    }

    // Guides drawn on the section plane
    for e in model.iter() {
        let ElementKind::Guide(g) = &e.kind else {
            continue;
        };
        let (a, b) = (frame.project(g.a), frame.project(g.b));
        if a.z.abs() > 0.01 || b.z.abs() > 0.01 {
            continue;
        }
        if let Some((a, b)) = crate::plan::guide_span(a.truncate(), b.truncate()) {
            items.push(PlanItem::Line {
                id: e.id,
                pen: Pen::Guide,
                a,
                b,
            });
        }
    }

    // Level datums across what the drawing shows, a metre past each side.
    let span = PlanView {
        items: items.clone(),
    }
    .bounds()
    .map_or((0.0, frame.length), |(lo, hi)| (lo.x, hi.x));
    items.extend(level_datums(model, span, scale));
    PlanView { items }
}

/// `d`, a section or elevation, without what lies below `h.bottom` or
/// above `h.top`. The level lines and heads within the limits stay whole
/// (a head reaching above the top is not cut away); those outside go.
pub fn crop_heights(model: &Model, d: Drawing, h: creabim_core::HeightLimits) -> Drawing {
    if h.is_none() {
        return d;
    }
    let (lo, hi) = (
        h.bottom.unwrap_or(f64::NEG_INFINITY),
        h.top.unwrap_or(f64::INFINITY),
    );
    if lo >= hi {
        return d;
    }
    let level_at = |id: &ElementId| match model.get(*id).map(|e| &e.kind) {
        Some(ElementKind::Level(l)) => Some(l.elevation),
        _ => None,
    };
    let (levels, rest): (Vec<_>, Vec<_>) = d.items.into_iter().partition(|it| match it {
        PlanItem::Line {
            id, pen: Pen::Grid, ..
        } => level_at(id).is_some(),
        PlanItem::Annotation { id, item } => {
            level_at(id).is_some() && matches!(item.shape, crate::annotation::Shape::Level { .. })
        }
        _ => false,
    });
    // far enough to keep everything along the view
    const FAR: f64 = 1e7;
    let mut out = crate::crop::crop(
        &Drawing { items: rest },
        DVec2::new(-FAR, lo.max(-FAR)),
        DVec2::new(FAR, hi.min(FAR)),
    );
    out.items.extend(levels.into_iter().filter(|it| {
        let id = match it {
            PlanItem::Line { id, .. } | PlanItem::Annotation { id, .. } => id,
            _ => return true,
        };
        level_at(id).is_some_and(|z| z >= lo - 1e-6 && z <= hi + 1e-6)
    }));
    out
}

/// What a section or elevation puts on its sheets: without the level
/// heads and their datum lines, unless the view asks for them there
/// ([`View::levels_on_sheets`](creabim_core::View)). Plans are left alone.
pub fn for_sheet(model: &Model, view: ElementId, mut d: Drawing) -> Drawing {
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return d;
    };
    if v.levels_on_sheets || !matches!(v.kind, creabim_core::ViewKind::Section { .. }) {
        return d;
    }
    let level =
        |id: &ElementId| matches!(model.get(*id).map(|e| &e.kind), Some(ElementKind::Level(_)));
    d.items.retain(|it| match it {
        PlanItem::Line {
            id, pen: Pen::Grid, ..
        } => !level(id),
        PlanItem::Annotation { id, item } => {
            !(level(id) && matches!(item.shape, crate::annotation::Shape::Level { .. }))
        }
        _ => true,
    });
    d
}

/// Level lines across a section or elevation spanning `span` along it, a
/// metre past each side, each with its head (name and elevation in the
/// project's units) at the right-hand end. `scale` sizes the heads.
pub fn level_datums(model: &Model, span: (f64, f64), scale: f64) -> Vec<PlanItem> {
    let look = crate::annotate::look_of(model, None, None);
    let mut items = Vec::new();
    for (e, l) in model.levels() {
        let (x0, x1) = (span.0 - 1.0, span.1 + 1.0);
        items.push(PlanItem::Line {
            id: e.id,
            pen: Pen::Grid,
            a: DVec2::new(x0, l.elevation),
            b: DVec2::new(x1, l.elevation),
        });
        items.push(PlanItem::Annotation {
            id: e.id,
            item: Box::new(crate::annotation::Annotation {
                shape: crate::annotation::Shape::Level {
                    at: DVec2::new(x1, l.elevation),
                    elevation: creabim_core::write_number(
                        model,
                        creabim_core::NumberKind::LevelHeads,
                        None,
                        l.elevation,
                    ),
                    line_end: None,
                },
                text: e.name.clone(),
                look,
                mm: scale / 1000.0,
            }),
        });
    }
    items
}

/// Lay out the level heads of a section or elevation drawn at `scale`:
/// heads the view turns off are left out, dragged ones go where they were
/// dragged, and the rest are spread apart where levels are too close for
/// their text, each joined to its datum line by a dog-leg.
pub fn lay_out_level_heads(
    items: &mut Vec<PlanItem>,
    heads: &std::collections::BTreeMap<ElementId, creabim_core::LevelHead>,
    scale: f64,
) {
    use crate::annotation::Shape;
    let mm = scale / 1000.0;
    items.retain(|it| match it {
        PlanItem::Annotation { id, item } if matches!(item.shape, Shape::Level { .. }) => {
            !heads.get(id).is_some_and(|h| h.hidden)
        }
        _ => true,
    });
    // (index, datum end, text size) of the heads left to place
    let mut auto: Vec<(usize, DVec2, f64)> = Vec::new();
    for (i, it) in items.iter_mut().enumerate() {
        let PlanItem::Annotation { id, item } = it else {
            continue;
        };
        let size = item.look.size;
        let Shape::Level { at, line_end, .. } = &mut item.shape else {
            continue;
        };
        match heads.get(id).and_then(|h| h.offset) {
            Some(off) if off.length() > 1e-9 => {
                *line_end = Some(*at);
                *at += off;
            }
            _ => auto.push((i, *at, size)),
        }
    }
    auto.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    // the height a head's two lines of text take, with a little air
    let gap = |size: f64| (size * 2.6 + 2.4) * mm;
    let ys = spread(
        &auto.iter().map(|a| a.1.y).collect::<Vec<_>>(),
        auto.iter().map(|a| gap(a.2)).fold(0.0, f64::max),
    );
    // heads too near another step out a little, so each has its dog-leg
    let crowded: Vec<bool> = (0..auto.len())
        .map(|k| {
            (0..auto.len())
                .any(|j| j != k && (auto[j].1.y - auto[k].1.y).abs() < gap(auto[k].2) - 1e-9)
        })
        .collect();
    for (k, (i, end, _)) in auto.iter().enumerate() {
        if !crowded[k] {
            continue;
        }
        if let PlanItem::Annotation { item, .. } = &mut items[*i] {
            if let Shape::Level { at, line_end, .. } = &mut item.shape {
                *line_end = Some(*end);
                *at = DVec2::new(end.x + 4.0 * mm, ys[k]);
            }
        }
    }
}

/// Heights for labels wanted at the sorted heights `want`, at least `gap`
/// apart: each crowd of labels is spread evenly about where it wants to be.
pub fn spread(want: &[f64], gap: f64) -> Vec<f64> {
    // clusters of (first index, count), merged until none overlap
    let mut clusters: Vec<(usize, usize, f64)> =
        want.iter().enumerate().map(|(i, y)| (i, 1, *y)).collect();
    let bottom = |c: &(usize, usize, f64)| c.2 - gap * (c.1 as f64 - 1.0) / 2.0;
    let top = |c: &(usize, usize, f64)| c.2 + gap * (c.1 as f64 - 1.0) / 2.0;
    loop {
        let clash = clusters
            .windows(2)
            .position(|w| bottom(&w[1]) - top(&w[0]) < gap - 1e-9);
        let Some(k) = clash else { break };
        let (a, b) = (clusters[k], clusters[k + 1]);
        let n = a.1 + b.1;
        let mean = want[a.0..a.0 + n].iter().sum::<f64>() / n as f64;
        clusters[k] = (a.0, n, mean);
        clusters.remove(k + 1);
    }
    let mut out = Vec::with_capacity(want.len());
    for c in &clusters {
        for j in 0..c.1 {
            out.push(bottom(c) + gap * j as f64);
        }
    }
    out
}

/// Section of a view element, if it is a section or elevation.
/// The frame of a parallel 3D view: unit vectors on screen and into it.
#[derive(Clone, Copy, Debug)]
pub struct AxoFrame {
    pub center: DVec3,
    pub right: DVec3,
    pub up: DVec3,
    pub forward: DVec3,
    /// Depth offset that puts the whole model in front of the viewer.
    pub radius: f64,
}

impl AxoFrame {
    /// Viewer at compass `azimuth` (0 = south, counter-clockwise) and
    /// `altitude` above the horizon, looking at the model's centre.
    pub fn new(model: &Model, azimuth: f64, altitude: f64) -> Self {
        let scene = crate::scene::drawn_scene(model);
        let (lo, hi) = scene
            .iter()
            .filter_map(|s| s.mesh.bounds())
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
            .map(|(a, b)| (a.as_dvec3(), b.as_dvec3()))
            .unwrap_or((DVec3::ZERO, DVec3::ONE));
        let (az, alt) = (azimuth.to_radians(), altitude.to_radians());
        let flat = DVec3::new(-az.sin(), az.cos(), 0.0);
        let forward = (flat * alt.cos() - DVec3::Z * alt.sin()).normalize();
        let right = DVec3::new(az.cos(), az.sin(), 0.0);
        Self {
            center: (lo + hi) / 2.0,
            right,
            up: right.cross(forward),
            forward,
            radius: (hi - lo).length() / 2.0 + 1.0,
        }
    }

    /// World point → (screen x, screen y, depth from the viewer).
    pub fn project(&self, p: DVec3) -> DVec3 {
        let d = p - self.center;
        DVec3::new(
            d.dot(self.right),
            d.dot(self.up),
            d.dot(self.forward) + self.radius,
        )
    }

    /// The viewing ray through a drawing point.
    pub fn ray(&self, p: DVec2) -> (DVec3, DVec3) {
        let o = self.center + self.right * p.x + self.up * p.y - self.forward * self.radius;
        (o, self.forward)
    }
}

/// A parallel 3D view of the whole model, hidden lines removed, optionally shaded.
pub fn axonometric_view(model: &Model, azimuth: f64, altitude: f64, shaded: bool) -> Drawing {
    axonometric_view_with(model, azimuth, altitude, style_of(shaded), false, &[])
}

/// [`axonometric_view`] drawn in `style`, with `reveal` drawing what is
/// hidden inside other elements dashed, cropped by `crop` (the view's crop
/// boxes). The view stays centred on the whole model, so cropping never
/// shifts it on a sheet.
pub fn axonometric_view_with(
    model: &Model,
    azimuth: f64,
    altitude: f64,
    style: ViewStyle,
    reveal: bool,
    crop: &[creabim_core::CropBox],
) -> Drawing {
    let scene = crate::scene::drawn_scene(model);
    axonometric_view_in(model, scene, azimuth, altitude, style, reveal, crop)
}

/// [`axonometric_view_with`] from a scene already built.
pub fn axonometric_view_in(
    model: &Model,
    mut scene: Vec<SceneItem>,
    azimuth: f64,
    altitude: f64,
    style: ViewStyle,
    reveal: bool,
    crop: &[creabim_core::CropBox],
) -> Drawing {
    crate::cropbox::crop_scene(model, &mut scene, crop);
    axo_drawing(model, &scene, azimuth, altitude, style, reveal, crop)
}

/// [`axonometric_view_in`] of a scene already cropped.
fn axo_drawing<S: std::borrow::Borrow<SceneItem> + Sync>(
    model: &Model,
    scene: &[S],
    azimuth: f64,
    altitude: f64,
    style: ViewStyle,
    reveal: bool,
    crop: &[creabim_core::CropBox],
) -> Drawing {
    let frame = AxoFrame::new(model, azimuth, altitude);
    let project = |p: DVec3| frame.project(p);
    let revealed = reveal.then(|| revealable(model));
    let (lines, image) = hidden_lines(
        model,
        scene,
        &project,
        frame.radius * 2.0,
        None,
        style,
        revealed.as_ref(),
        None,
    );
    let voids = if crop.is_empty() {
        void_lines(model, &project, frame.radius * 2.0, None)
    } else {
        // only the shafts' edges inside the crop boxes
        let keep = |p: DVec3| {
            crop.iter()
                .any(|b| p.cmpge(b.min - 1e-6).all() && p.cmple(b.max + 1e-6).all())
        };
        void_lines_where(model, &project, frame.radius * 2.0, &keep)
    };
    PlanView {
        items: image.into_iter().chain(lines).chain(voids).collect(),
    }
}

/// The edges of `model`'s shafts seen through `project`, dashed: they
/// are empty space, so a section, elevation or 3D view shows where they
/// run without hiding anything, and they can be clicked there.
fn void_lines(
    model: &Model,
    project: &dyn Fn(DVec3) -> DVec3,
    depth: f64,
    crop: Option<(f64, f64)>,
) -> Vec<PlanItem> {
    let mut out = Vec::new();
    for (id, a, b) in shaft_edges(model) {
        let Some((a, b)) = clip_segment(project(a), project(b), 1e-4, depth) else {
            continue;
        };
        let (a, b) = match crop {
            Some((x0, x1)) => match crop_along(a, b, x0, x1) {
                Some(seg) => seg,
                None => continue,
            },
            None => (a, b),
        };
        out.push(PlanItem::Line {
            id,
            pen: Pen::Hidden,
            a: a.truncate(),
            b: b.truncate(),
        });
    }
    out
}

/// [`void_lines`] of a cropped 3D view: the edges with both ends in `keep`.
fn void_lines_where(
    model: &Model,
    project: &dyn Fn(DVec3) -> DVec3,
    depth: f64,
    keep: &dyn Fn(DVec3) -> bool,
) -> Vec<PlanItem> {
    shaft_edges(model)
        .into_iter()
        .filter(|(_, a, b)| keep(*a) && keep(*b))
        .filter_map(|(id, a, b)| {
            let (a, b) = clip_segment(project(a), project(b), 1e-4, depth)?;
            Some(PlanItem::Line {
                id,
                pen: Pen::Hidden,
                a: a.truncate(),
                b: b.truncate(),
            })
        })
        .collect()
}

/// Every edge of every shaft: its outline at its base and its top, and
/// its corners between them.
pub fn shaft_edges(model: &Model) -> Vec<(ElementId, DVec3, DVec3)> {
    let mut out = Vec::new();
    for e in model.iter() {
        let ElementKind::Shaft(sh) = &e.kind else {
            continue;
        };
        let (z0, z1) = sh.span(model);
        let n = sh.boundary.len();
        for i in 0..n {
            let (p, q) = (sh.boundary[i], sh.boundary[(i + 1) % n]);
            out.push((e.id, p.extend(z0), q.extend(z0)));
            out.push((e.id, p.extend(z1), q.extend(z1)));
            out.push((e.id, p.extend(z0), p.extend(z1)));
        }
    }
    out
}

pub(crate) type Faces = Vec<(ElementId, [f32; 3], Vec<[DVec3; 3]>)>;

/// The elements a view showing hidden elements draws dashed when they are
/// inside another: everything but doors and windows, which sit in their
/// own holes.
fn revealable(model: &Model) -> HashSet<ElementId> {
    model
        .iter()
        .filter(|e| !matches!(e.kind, ElementKind::Opening(_)))
        .map(|e| e.id)
        .collect()
}

/// Feature edges of `scene` seen through `project`, hidden parts removed
/// (all of them kept in [`ViewStyle::Wireframe`]). `project` maps world
/// points to (x, y, depth); only `0..=depth` is drawn, and with `crop`,
/// only `x` within that range. Shaded, it also returns an image of the
/// surfaces, lit from the viewer's upper left. Edges of the
/// `reveal` elements that are hidden because they are inside another
/// element (behind its near face and in front of its far one) come back
/// dashed, as [`Pen::Hidden`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn hidden_lines<S: std::borrow::Borrow<SceneItem> + Sync>(
    model: &Model,
    scene: &[S],
    project: &(dyn Fn(DVec3) -> DVec3 + Sync),
    depth: f64,
    crop: Option<(f64, f64)>,
    style: ViewStyle,
    reveal: Option<&HashSet<ElementId>>,
    through: Option<&HashSet<ElementId>>,
) -> (Vec<PlanItem>, Option<PlanItem>) {
    let shade = style == ViewStyle::Shaded;
    let wire = style == ViewStyle::Wireframe;
    let faces = project_faces(scene, project, depth);
    let (lo, hi) = extents(&faces, crop);
    let mut zbuf = DepthBuffer::render(&faces, lo, hi, shade);
    if reveal.is_some() || through.is_some() {
        zbuf.render_backs(&faces);
    }
    let image = zbuf.image();
    if !wire {
        // the 3 × 3 lookup pays for itself only with many edges to sample
        let tris: usize = faces.iter().map(|f| f.2.len()).sum();
        zbuf.prepare_sampling(tris > 100_000);
    }
    // what each item's faces are finished in: where two items of one
    // surface material meet flush, the seam between them is no edge
    // (a lintel rendered like the columns under it, George 2026-12-04)
    let surfaces = surface_materials(model, scene);
    zbuf.surfaces = surfaces;
    let zbuf = &zbuf;
    // each element's edges on its own core; the lines kept in scene order
    // the direction depth grows in, in world terms: a curved wall's seams
    // draw only where they are its outline from here (owner, Nov 2026)
    let o = project(DVec3::ZERO);
    let view = Vec3::new(
        (project(DVec3::X).z - o.z) as f32,
        (project(DVec3::Y).z - o.z) as f32,
        (project(DVec3::Z).z - o.z) as f32,
    );
    let per_item = par_map(scene, |index, s| {
        let s: &SceneItem = s.borrow();
        let mut items = Vec::new();
        let mut seen: Vec<(ElementId, DVec3, DVec3)> = Vec::new();
        let seen_through = through.is_some_and(|r| r.contains(&s.id));
        // a roof truss's members butt one another flush: each keeps its
        // outline, a chord's edge running on past the webs on it (George
        // 2026-12-09, Rez G)
        // so do a fence's slabs and boards, one on another
        let slats = s
            .layer
            .and_then(|l| crate::fence::part_of(model, s.id, l))
            .is_some_and(|p| {
                use creabim_core::fence::FencePart;
                matches!(p, FencePart::Concrete | FencePart::Boards)
            });
        let joints = slats || model.get(s.id).is_some_and(creabim_core::truss::is_truss);
        let revealed = seen_through || reveal.is_some_and(|r| r.contains(&s.id));
        // wholly behind what is drawn in front of it: no edge can show
        if !wire && !revealed {
            if let Some((lo, hi)) = s.mesh.bounds() {
                let corners = (0..8).map(|k| {
                    project(DVec3::new(
                        if k & 1 == 0 { lo.x } else { hi.x } as f64,
                        if k & 2 == 0 { lo.y } else { hi.y } as f64,
                        if k & 4 == 0 { lo.z } else { hi.z } as f64,
                    ))
                });
                let (a, b) = corners.fold(
                    (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
                    |(a, b), p| (a.min(p), b.max(p)),
                );
                if a.z > 1e-4 && zbuf.hides_box(a, b) {
                    return (seen, items);
                }
            }
        }
        // a gutter or a downpipe: its outline only, not the seams of its
        // round's facets (a line along the downpipe's axis, George
        // 2026-12-10)
        // a drain pipe too, with its fittings' sockets: their steps
        // (George 2026-12-12: "v reze to vyzerá zvláštne")
        let outline_only = model.get(s.id).is_some_and(|e| {
            crate::looks::is_gutter_or_downpipe(e)
                || matches!(&e.kind, ElementKind::Pipe(p)
                    if p.height_mm.is_none()
                        && creabim_services::fittings::is_drain(p.kind()))
        });
        // a fence's mesh by its wires, thinned out, drawn on their near side
        let wires = s.layer.and_then(|l| {
            let part = crate::fence::part_of(model, s.id, l)?;
            let ElementKind::Fence(f) = &model.get(s.id)?.kind else {
                return None;
            };
            (part == creabim_core::fence::FencePart::Mesh).then(|| {
                let near = view.normalize_or_zero().as_dvec3() * -0.01;
                crate::fence::wire_lines(model, f)
                    .into_iter()
                    .map(|(a, b)| (a + near, b + near))
                    .collect::<Vec<_>>()
            })
        });
        let edges = if let Some(wires) = wires {
            wires
        } else if outline_only {
            outline_edges_seen(s, view)
        } else {
            feature_edges_seen(s, view)
        };
        for (a, b) in edges {
            let Some((a, b)) = clip_segment(project(a), project(b), 1e-4, depth) else {
                continue;
            };
            let (a, b) = match crop {
                Some((x0, x1)) => match crop_along(a, b, x0, x1) {
                    Some(seg) => seg,
                    None => continue,
                },
                None => (a, b),
            };
            if wire {
                items.push(PlanItem::Line {
                    id: s.id,
                    pen: Pen::Projection,
                    a: a.truncate(),
                    b: b.truncate(),
                });
                continue;
            }
            if !revealed && zbuf.hidden_along(a, b) {
                continue;
            }
            let across = (b - a).truncate().perp().normalize_or_zero();
            for (p, q) in zbuf.runs(a, b, |p| {
                zbuf.visible(p) && (joints || !zbuf.seam(p, across))
            }) {
                seen.push((s.id, p, q));
            }
            if revealed {
                let hid =
                    |p: DVec3| !zbuf.visible(p) && (seen_through || zbuf.inside_other(p, index));
                for (p, q) in zbuf.runs(a, b, hid) {
                    items.push(PlanItem::Line {
                        id: s.id,
                        pen: Pen::Hidden,
                        a: p.truncate(),
                        b: q.truncate(),
                    });
                }
            }
        }
        (seen, items)
    });
    let mut seen = Vec::new();
    let mut items = Vec::new();
    for (s, h) in per_item {
        seen.extend(s);
        items.extend(h);
    }
    let seen = if wire { seen } else { one_line_per_edge(seen) };
    let items: Vec<PlanItem> = seen
        .into_iter()
        .map(|(id, a, b)| PlanItem::Line {
            id,
            pen: Pen::Projection,
            a: a.truncate(),
            b: b.truncate(),
        })
        .chain(items)
        .collect();
    (items, image)
}

/// A piece an elevation's plane passes through: its element, outline,
/// whether it is the ground, and the stretch of the drawing it is in.
type AirPiece = (ElementId, Vec<DVec2>, bool, (f64, f64));

/// The edges of the pieces an elevation's plane passes through, as
/// heavy lines, where they meet the air: not where two pieces touch, not
/// at the ends of the drawing (`from`, `to` along it) and not under the
/// ground (`true` with a piece of the site: its underside is no edge).
fn air_edges(pieces: &[AirPiece]) -> Vec<PlanItem> {
    const ON: f64 = 1e-3;
    // every piece's edges, with the way out of it
    let mut edges: Vec<(usize, ElementId, DVec2, DVec2, bool)> = vec![];
    for (k, (id, pts, ground, (from, to))) in pieces.iter().enumerate() {
        let area: f64 = (0..pts.len())
            .map(|i| pts[i].perp_dot(pts[(i + 1) % pts.len()]))
            .sum();
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            let d = b - a;
            if d.length_squared() < 1e-12 {
                continue;
            }
            // at the drawing's ends: where it stops, not air
            if ((a.x - from).abs() < ON && (b.x - from).abs() < ON)
                || ((a.x - to).abs() < ON && (b.x - to).abs() < ON)
            {
                continue;
            }
            let out = if area > 0.0 {
                DVec2::new(d.y, -d.x)
            } else {
                DVec2::new(-d.y, d.x)
            };
            let under = *ground && out.normalize().y < -0.5;
            edges.push((k, *id, a, b, under));
        }
    }
    if edges.len() > 20_000 {
        return vec![];
    }
    let mut items = vec![];
    for (i, &(k, id, a, b, under)) in edges.iter().enumerate() {
        if under {
            continue;
        }
        let d = b - a;
        let len = d.length();
        let u = d / len;
        let n = u.perp();
        // where another piece's edge lies along it: the two pieces touch
        let mut covered: Vec<(f64, f64)> = vec![];
        for (j, &(kj, _, p, q, _)) in edges.iter().enumerate() {
            if j == i || kj == k {
                continue;
            }
            if n.dot(p - a).abs() > ON || n.dot(q - a).abs() > ON {
                continue;
            }
            let (tp, tq) = (u.dot(p - a) / len, u.dot(q - a) / len);
            let (t0, t1) = (tp.min(tq).max(0.0), tp.max(tq).min(1.0));
            if t1 > t0 {
                covered.push((t0, t1));
            }
        }
        covered.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut t = 0.0;
        let mut keep = |from: f64, to: f64| {
            if (to - from) * len > 1e-4 {
                items.push(PlanItem::Line {
                    id,
                    pen: Pen::Cut,
                    a: a + d * from,
                    b: a + d * to,
                });
            }
        };
        for (c0, c1) in covered {
            if c0 > t {
                keep(t, c0);
            }
            t = t.max(c1);
        }
        if t < 1.0 {
            keep(t, 1.0);
        }
    }
    items
}

/// Lines nearer together than this, side by side, draw as one, m: the
/// edges of a render and of the insulation it wraps round a window's
/// reveal, 5 mm apart (George 2026-12-04: "na hranách vždy iba jedna
/// čiara, vonkajší obrys").
const ONE_LINE: f64 = 0.015;

/// The seen edges `(element, a, b)` (drawing x, y and depth) with each
/// edge that runs alongside a nearer one, less than [`ONE_LINE`] from
/// it, left out where they run together: the nearer, the outline, is
/// the one line drawn.
fn one_line_per_edge(lines: Vec<(ElementId, DVec3, DVec3)>) -> Vec<(ElementId, DVec3, DVec3)> {
    // by direction and by distance from the origin, in buckets as wide
    // as the tolerance: a line's neighbours are in its own bucket and
    // the ones next to it
    const TURN: f64 = 0.002;
    let key = |a: DVec3, b: DVec3| -> Option<(i64, i64)> {
        let d = (b - a).truncate();
        if d.length_squared() < 1e-12 {
            return None;
        }
        let mut angle = d.y.atan2(d.x);
        if angle < 0.0 {
            angle += std::f64::consts::PI;
        }
        if angle >= std::f64::consts::PI - TURN / 2.0 {
            angle -= std::f64::consts::PI;
        }
        let n = DVec2::new(-angle.sin(), angle.cos());
        let off = n.dot(a.truncate());
        Some((
            (angle / TURN).round() as i64,
            (off / ONE_LINE).floor() as i64,
        ))
    };
    let mut buckets: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, (_, a, b)) in lines.iter().enumerate() {
        if let Some(k) = key(*a, *b) {
            buckets.entry(k).or_default().push(i);
        }
    }
    let mut out = Vec::with_capacity(lines.len());
    for (i, &(id, a, b)) in lines.iter().enumerate() {
        let Some((ka, ko)) = key(a, b) else {
            out.push((id, a, b));
            continue;
        };
        let d = (b - a).truncate();
        let len = d.length();
        let u = d / len;
        let n = u.perp();
        // the stretches of a-b (as parts of its length) a nearer line covers
        let mut covered: Vec<(f64, f64)> = vec![];
        for kk in ka - 1..=ka + 1 {
            {
                for dof in -1..=1 {
                    let Some(others) = buckets.get(&(kk, ko + dof)) else {
                        continue;
                    };
                    for &j in others {
                        if j == i {
                            continue;
                        }
                        let (_, p, q) = lines[j];
                        let e = (q - p).truncate();
                        if e.length_squared() < 1e-12
                            || u.perp_dot(e.normalize()).abs() > TURN * 2.0
                        {
                            continue;
                        }
                        let (dp, dq) = (
                            n.dot(p.truncate() - a.truncate()),
                            n.dot(q.truncate() - a.truncate()),
                        );
                        if dp.abs() > ONE_LINE || dq.abs() > ONE_LINE {
                            continue;
                        }
                        let (tp, tq) = (
                            u.dot(p.truncate() - a.truncate()) / len,
                            u.dot(q.truncate() - a.truncate()) / len,
                        );
                        let (t0, t1) = (tp.min(tq).max(0.0), tp.max(tq).min(1.0));
                        if t1 - t0 < 1e-6 {
                            continue;
                        }
                        // nearer where they run together, by a mm at least
                        let tm = (t0 + t1) / 2.0;
                        let mine = a.z + (b.z - a.z) * tm;
                        let at = if (tq - tp).abs() < 1e-12 {
                            0.0
                        } else {
                            (tm - tp) / (tq - tp)
                        };
                        let theirs = p.z + (q.z - p.z) * at;
                        if theirs < mine - 0.001 {
                            covered.push((t0, t1));
                        }
                    }
                }
            }
        }
        if covered.is_empty() {
            out.push((id, a, b));
            continue;
        }
        covered.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut t = 0.0;
        let keep = |from: f64, to: f64, out: &mut Vec<_>| {
            if (to - from) * len > 1e-4 {
                out.push((id, a + (b - a) * from, a + (b - a) * to));
            }
        };
        for (c0, c1) in covered {
            if c0 > t {
                keep(t, c0, &mut out);
            }
            t = t.max(c1);
        }
        if t < 1.0 {
            keep(t, 1.0, &mut out);
        }
    }
    out
}

/// The material each scene item's faces are finished in, where flush faces
/// of two items in it draw as one surface with no line between them
/// (George 2026-12-04: "prvky prechádzajúce cez seba s rovnakým
/// materiálom" — a lintel rendered like the columns it rests on). A
/// layer's own material, else the element's. Doors, windows, objects,
/// cutters and finished parts (glass, handles) keep their outlines: two
/// windows side by side are two windows, whatever their frames are made of.
fn surface_materials<S: std::borrow::Borrow<SceneItem>>(
    model: &Model,
    scene: &[S],
) -> Vec<Option<ElementId>> {
    scene
        .iter()
        .map(|s| {
            let s: &SceneItem = s.borrow();
            if s.ghost || s.finish.is_some() {
                return None;
            }
            let e = model.get(s.id)?;
            if matches!(e.kind, ElementKind::Opening(_) | ElementKind::Object(_)) {
                return None;
            }
            match s.layer {
                Some(l) => l.material,
                None => creabim_core::library::material_slot(e).flatten(),
            }
        })
        .map(|m| m.filter(|id| model.get(*id).is_some()))
        .collect()
}

/// The live drawing of a view element, annotations included.
/// A renovation stage's colours: what is taken down washed yellow, what is
/// built red, over their cut; in the demolition stage a new door's or
/// window's hole in an existing wall is drawn as demolition instead of the
/// door or window.
fn reno_colours(model: &Model, stage: creabim_core::reno::RenoView, items: &mut Vec<PlanItem>) {
    use creabim_core::reno;
    // new doors and windows in walls that stand now: in the demolition
    // stage a yellow hole in place of the door, in the new state the door
    // with its part of the wall in red
    let holes: std::collections::HashSet<ElementId> = match stage {
        reno::RenoView::Existing => Default::default(),
        _ => reno::new_holes(model).into_iter().collect(),
    };
    let demolition = stage == reno::RenoView::Demolition;
    if !holes.is_empty() {
        if demolition {
            items.retain(|it| !holes.contains(&it.id()));
        }
        for &id in &holes {
            let Some(ElementKind::Opening(o)) = model.get(id).map(|e| &e.kind) else {
                continue;
            };
            let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
                continue;
            };
            let (d, n) = (w.direction(), w.direction().perp() * (w.thickness / 2.0));
            let (a, b) = (w.start + d * o.offset, w.start + d * (o.offset + o.width));
            let points = vec![a - n, b - n, b + n, a + n];
            items.push(PlanItem::Tint {
                id,
                points: points.clone(),
                rgb: if demolition {
                    reno::DEMOLISHED
                } else {
                    reno::NEW
                },
            });
            if demolition {
                items.push(PlanItem::Polygon {
                    id,
                    pen: crate::plan::Pen::Projection,
                    points,
                });
            }
        }
    }
    let mut tints = vec![];
    for it in items.iter() {
        let (id, points) = match it {
            PlanItem::Fill { id, points, .. } => (id, points),
            PlanItem::Polygon {
                id,
                pen: crate::plan::Pen::Cut,
                points,
            } => (id, points),
            _ => continue,
        };
        let Some(e) = model.get(*id) else { continue };
        if !reno::has_state(&e.kind) {
            continue;
        }
        if let Some(rgb) = stage.colour(reno::state(e)) {
            tints.push(PlanItem::Tint {
                id: *id,
                points: points.clone(),
                rgb,
            });
        }
    }
    items.extend(tints);
    items.extend(opening_colours(model, stage, items));
}

/// A door or window taken down or put in, drawn in its stage's colour
/// (George 2026-12-09: "prečo mi búrané dvere nekreslí žltou"): it has no
/// cut fill to wash as a wall has, so its own linework (frame, leaf,
/// swing, glass) is drawn over again in yellow or red, its frame and leaf
/// washed in it too. The wall carrying on over a door (a dash and two
/// dots) is the wall's, left as it is. A door in a wall taken down goes
/// with it.
fn opening_colours(
    model: &Model,
    stage: creabim_core::reno::RenoView,
    items: &[PlanItem],
) -> Vec<PlanItem> {
    use creabim_core::reno;
    let colour = |id: ElementId| -> Option<[f32; 3]> {
        let e = model.get(id)?;
        let ElementKind::Opening(o) = &e.kind else {
            return None;
        };
        // a door goes with the wall it is in
        let host = model.get(o.host).map(reno::state);
        let state = match host {
            Some(reno::Reno::Demolished) => reno::Reno::Demolished,
            _ => reno::state(e),
        };
        stage.colour(state)
    };
    // a pen's paper width, a touch over it so the colour covers the ink
    let width = |pen: &Pen| crate::paper::pen_stroke(*pen).width.max(0.18) + 0.07;
    let mut out = vec![];
    for it in items {
        let Some(rgb) = colour(it.id()) else { continue };
        match it {
            PlanItem::Line { id, pen, a, b } if !matches!(pen, Pen::Overhead | Pen::Guide) => out
                .push(PlanItem::Curve {
                    id: *id,
                    points: vec![*a, *b],
                    rgb,
                    dashed: matches!(pen, Pen::Hidden | Pen::HiddenCut),
                    width: width(pen),
                }),
            PlanItem::Arc {
                id,
                pen,
                center,
                radius,
                start,
                end,
            } => {
                let n = 24;
                let points = (0..=n)
                    .map(|i| {
                        let t = start + (end - start) * i as f64 / n as f64;
                        *center + DVec2::from_angle(t) * *radius
                    })
                    .collect();
                out.push(PlanItem::Curve {
                    id: *id,
                    points,
                    rgb,
                    dashed: matches!(pen, Pen::Hidden | Pen::HiddenCut),
                    width: width(pen),
                })
            }
            PlanItem::Polygon { id, pen, points }
                if points.len() > 2 && !matches!(pen, Pen::Overhead | Pen::Guide) =>
            {
                let mut ring = points.clone();
                ring.push(points[0]);
                out.push(PlanItem::Tint {
                    id: *id,
                    points: points.clone(),
                    rgb,
                });
                out.push(PlanItem::Curve {
                    id: *id,
                    points: ring,
                    rgb,
                    dashed: matches!(pen, Pen::Hidden | Pen::HiddenCut),
                    width: width(pen),
                })
            }
            _ => {}
        }
    }
    out
}

thread_local! {
    /// Set while a plan drawn as another plan's underlay is drawn.
    static UNDERLAID: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What a trade's plan leaves out of the building (George 2026-11-25:
/// "v pôdoryse ZTI, VYK, ELI, Medi plyny, VZT nechcem vidieť vence, ani
/// podhľady, ani preklady"): beams (ring beams, lintels and the boards
/// wrapped round them), suspended ceilings, and the wall carrying on over
/// a door above the cut (its lintel, a dash and two dots).
fn trade_plan_leaves_out(model: &Model, it: &PlanItem) -> bool {
    match model.get(it.id()).map(|e| &e.kind) {
        Some(ElementKind::Beam(_) | ElementKind::Ceiling(_)) => true,
        Some(ElementKind::Opening(_)) => matches!(
            it,
            PlanItem::Line {
                pen: crate::plan::Pen::Overhead,
                ..
            }
        ),
        _ => false,
    }
}

pub fn view_drawing(model: &Model, view: ElementId) -> Option<Drawing> {
    view_drawing_with(model, view, false)
}

/// [`view_drawing`], with `xray` drawing what is hidden inside other
/// elements whether or not the view shows it: for a view seen in X-ray
/// while working, which its sheets don't follow.
pub fn view_drawing_with(model: &Model, view: ElementId, xray: bool) -> Option<Drawing> {
    let d = view_drawing_built(model, view, xray)?;
    // a cut section's fills noted for the legends of materials beside it
    // (George 2026-12-12), so a legend never draws the section again
    if !xray && is_cut_section(model, view) {
        note_cut_fills(model, view, &d);
    }
    Some(d)
}

/// Is `view` a section that cuts (or a detail called out from one)?
pub fn is_cut_section(model: &Model, view: ElementId) -> bool {
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return false;
    };
    // (a section of the excavations cuts nothing built)
    if crate::excavplan::is_section(v) {
        return false;
    }
    let kind = v
        .callout
        .and_then(|c| match model.get(c.parent).map(|p| &p.kind) {
            Some(ElementKind::View(p)) => Some(&p.kind),
            _ => None,
        })
        .unwrap_or(&v.kind);
    matches!(kind, creabim_core::ViewKind::Section { cut: true, .. })
}

/// What a cut section fills: each element's id with the hatches its cut
/// shows, as the section is drawn (its hidden elements, its height
/// limits, a structural section's bearing layers only).
pub type CutFills = std::sync::Arc<Vec<(ElementId, Hatch)>>;

/// The cut fills of the sections drawn lately: by the model's drawing
/// revision and the view.
static CUT_FILLS: std::sync::Mutex<Vec<((u64, ElementId), CutFills)>> =
    std::sync::Mutex::new(Vec::new());
const CUT_FILLS_KEPT: usize = 64;

fn note_cut_fills(model: &Model, view: ElementId, d: &Drawing) -> CutFills {
    let mut out: Vec<(ElementId, Hatch)> = vec![];
    for it in &d.items {
        if let PlanItem::Fill { id, hatch, .. } = it {
            // a cut redrawn by hand is still its element's
            let id = crate::redraw::redraws(model, *id).unwrap_or(*id);
            if *hatch != Hatch::Empty && !out.contains(&(id, *hatch)) {
                out.push((id, *hatch));
            }
        }
        // a system lintel cut is crossed, not filled: noted without a
        // hatch, for the legend to name the pieces (George 2026-12-15)
        if let PlanItem::Polygon {
            id,
            pen: Pen::Symbol,
            ..
        } = it
        {
            let system = matches!(model.get(*id).map(|e| &e.kind),
                Some(ElementKind::Beam(b)) if b.lintel.as_ref().is_some_and(|l| l.cast.is_none()));
            if system && !out.contains(&(*id, Hatch::Empty)) {
                out.push((*id, Hatch::Empty));
            }
        }
    }
    let fills = std::sync::Arc::new(out);
    let rev = model.drawing_revision();
    if rev != 0 {
        let mut cache = CUT_FILLS.lock().unwrap_or_else(|e| e.into_inner());
        cache.retain(|(k, _)| *k != (rev, view));
        if cache.len() >= CUT_FILLS_KEPT {
            cache.remove(0);
        }
        cache.push(((rev, view), fills.clone()));
    }
    fills
}

/// What the cut section `view` fills ([`CutFills`]): as drawn last for
/// this revision of the model, else drawn now.
pub fn cut_fills(model: &Model, view: ElementId) -> CutFills {
    let rev = model.drawing_revision();
    if rev != 0 {
        let cache = CUT_FILLS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, f)) = cache.iter().find(|(k, _)| *k == (rev, view)) {
            return f.clone();
        }
    }
    match view_drawing_built(model, view, false) {
        Some(d) => note_cut_fills(model, view, &d),
        None => std::sync::Arc::new(vec![]),
    }
}

fn view_drawing_built(model: &Model, view: ElementId, xray: bool) -> Option<Drawing> {
    let e = model.get(view)?;
    let ElementKind::View(v) = &e.kind else {
        return None;
    };
    // as its view template has it
    let resolved = creabim_core::styles::resolved(model, v);
    let v = resolved.as_ref();
    let reveal = v.show_hidden || xray;
    let style = v.style;
    // what the view leaves out: gone from the model it is drawn from, and
    // from the drawing (for what has to stay in that model, like levels)
    // (with what is off by default in it: the krov in a storey's plan)
    let (mut hidden, undrawn) = creabim_core::visibility::ViewHidden::split(model, v);
    // what is set to show whatever its category or profession, and what is
    // set not to (George 2026-12-21)
    let own = creabim_core::display::own(model, Some(v));
    let by_choice = |id: ElementId| own.shown.contains_key(&id);
    // the buildings around ours stand in the site plan and in 3D only: a
    // neighbour's house in an elevation or a storey's plan would spread
    // the drawing over it (one set to show there does)
    let around = match &v.kind {
        creabim_core::ViewKind::Plan { .. } => !v.graphics.range.is_site(),
        creabim_core::ViewKind::Section { .. } => true,
        _ => false,
    };
    if around {
        hidden.extend(model.iter().filter_map(|e| {
            matches!(&e.kind, ElementKind::FreeMesh(m) if m.context && !by_choice(e.id))
                .then_some(e.id)
        }));
    }
    // a section never hides its own drawing, even with section marks off
    hidden.remove(&view);
    // a trade's plan marks the sections cut in it, its own, though its
    // mode hides the section marks: those are the architect's (George
    // 2026-12-06: VZT sections seen only in the VZT plan, as STA's are
    // only in the STA plans); one hidden by itself stays hidden
    if let (creabim_core::ViewKind::Plan { .. }, Some(trade), false) =
        (&v.kind, v.trade, v.coordination)
    {
        hidden.retain(|id| {
            v.hidden.elements.contains(id)
                || own.hidden.contains(id)
                || !matches!(model.get(*id).map(|e| &e.kind),
                    Some(ElementKind::View(s)) if s.trade == Some(trade)
                        && matches!(s.kind, creabim_core::ViewKind::Section { .. }))
        });
    }
    // a site object chosen for this plan stays in it, whatever categories
    // the view hides (a site plan hiding the furniture); hidden by itself,
    // it goes
    if matches!(v.kind, creabim_core::ViewKind::Plan { .. }) {
        let shown_site = |id: ElementId| {
            model.get(id).is_some_and(|x| {
                crate::siteobjects::is_site_object(model, x)
                    && crate::siteobjects::shown(model, x, view)
            })
        };
        hidden.retain(|id| {
            v.hidden.elements.contains(id)
                || own.hidden.contains(id)
                || !(shown_site(*id)
                    // and its abbreviation's tag with it (George 2026-12-03)
                    || matches!(model.get(*id).map(|e| &e.kind),
                        Some(ElementKind::Tag(t)) if t.view == view && shown_site(t.host)))
        });
    }
    // a section of the excavations is marked in their plan alone, and
    // drawn on its own: the ground dug, without the building
    if matches!(v.kind, creabim_core::ViewKind::Plan { .. }) && !v.graphics.range.excavation {
        hidden.extend(crate::excavplan::sections(model));
    }
    if crate::excavplan::is_section(v) {
        let mut d = Drawing {
            items: crate::excavplan::section(model, view, v),
        };
        d.items
            .extend(crate::annotate::annotations_of(model, model, view, v));
        d.items.retain(|it| !hidden.contains(&it.id()));
        crate::annotate::place_dimension_texts(&mut d.items, v.scale / 1000.0);
        crate::annotate::break_dimensions(&mut d.items, v.scale / 1000.0);
        apply_drawing_style(model, &mut d.items, v.graphics.drawing_style);
        apply_hatch_ground(
            model,
            &mut d.items,
            v.graphics.drawing_style,
            v.graphics.hatch_ground,
        );
        return Some(crop_heights(model, d, v.heights));
    }
    // a renovation stage: drawn from the model as it stands then, without
    // what is not there (doors not yet cut leave no hole)
    let staged;
    // (the whole model: what the new state walls up, see crate::infill)
    let whole = model;
    let model = match v.reno {
        Some(stage) => {
            staged = creabim_core::reno::staged(model, stage);
            &staged
        }
        None => model,
    };
    // sections and 3D drawings start from the scene shared by every view
    // of this revision, less what the view hides
    let full = model;
    let scene = || -> Vec<SceneItem> {
        crate::scene::shared_scene(full)
            .iter()
            .filter(|i| !i.ghost && !i.is_lining() && !hidden.contains(&i.id))
            .cloned()
            .collect()
    };
    let filtered;
    let model = if hidden.is_empty() {
        model
    } else {
        filtered = creabim_core::visibility::without(model, &hidden);
        &filtered
    };
    // a detail view is drawn from the plan or section it is called out
    // from, so it follows that view's line and cut
    let kind = v
        .callout
        .and_then(|c| match model.get(c.parent).map(|p| &p.kind) {
            Some(ElementKind::View(p)) if p.callout.is_none() => Some(&p.kind),
            _ => None,
        })
        .unwrap_or(&v.kind);
    // another plan drawn under this one, laid in last
    let mut view_underlay: Option<Vec<PlanItem>> = None;
    let mut d = match kind {
        // seen from above, nothing is cut: no rooms, no underlay
        creabim_core::ViewKind::Plan { level, cut_height } if v.graphics.range.from_above => {
            let mut d = crate::ranges::plan(model, v, *level, *cut_height);
            crate::members::size_slope_arrows(model, &mut d.items, v.scale / 1000.0);
            crate::stairmarks::size_texts(model, &mut d.items, v.scale / 1000.0);
            d
        }
        creabim_core::ViewKind::Plan { level, cut_height } => {
            // with the other levels its range reaches
            let mut d = crate::ranges::plan(model, v, *level, *cut_height);
            if reveal {
                crate::plan::reveal_covered(model, &mut d.items);
            }
            if v.ceiling_plan {
                crate::rooms::as_ceiling_plan(model, &mut d.items);
            } else {
                // the penetrations' labels, at the view's scale
                d.items.extend(crate::plan::penetration_labels(
                    model,
                    *level,
                    *cut_height,
                    v.scale / 1000.0,
                ));
            }
            // the roofs' slope arrows and pitches at the view's scale
            crate::members::size_slope_arrows(model, &mut d.items, v.scale / 1000.0);
            crate::stairmarks::size_texts(model, &mut d.items, v.scale / 1000.0);
            // rooms under everything, separators and ceilings with them
            let mut rooms = crate::rooms::plan_items(model, v, *level, *cut_height);
            // with the pens the view's graphics give their categories
            crate::plan::category_pens(model, &mut rooms, &v.graphics);
            rooms.append(&mut d.items);
            d.items = rooms;
            // the rooms' tiling over the fixtures and cabinets
            let mut tiling = crate::rooms::tiling_items(model, v, *level);
            crate::plan::category_pens(model, &mut tiling, &v.graphics);
            d.items.append(&mut tiling);
            // a trade's plan (ZTI, VYK, VZT, ELI, medical gases) shows no
            // ring beams, lintels or suspended ceilings (George 2026-11-25)
            if v.trade.is_some() && !v.coordination {
                d.items
                    .retain(|it| by_choice(it.id()) || !trade_plan_leaves_out(model, it));
            }
            // another level traced underneath, under the linework but
            // (over the fills, so a footing's or a slab's doesn't hide it)
            match (
                v.underlay.level(model, *level),
                v.underlay.view(model, view),
            ) {
                (Some(under), _) => {
                    let items = crate::plan::underlay_items(model, under, *cut_height);
                    splice_underlay(&mut d.items, items);
                }
                // another plan as it is drawn, whole: the site plan under
                // a floor, another profession's plan under this one
                // (George 2026-12-08). Drawn from the whole model and
                // laid in at the end, so this view's own filters (a
                // trade's plan leaving out the other trades' pipes, a
                // floor plan the terrain) don't take it apart (one deep:
                // an underlay's own underlay isn't drawn)
                (None, Some(other)) if !UNDERLAID.with(|u| u.get()) => {
                    UNDERLAID.with(|u| u.set(true));
                    let o = view_drawing(full, other);
                    UNDERLAID.with(|u| u.set(false));
                    view_underlay = o.map(|o| crate::plan::as_underlay(full, o.items));
                }
                _ => {}
            }
            d
        }
        creabim_core::ViewKind::Section {
            start,
            end,
            depth,
            cut,
        } => {
            // the shared scene itself, not a copy of it
            let shared = crate::scene::shared_scene(full);
            // a structural section: only what carries (George 2026-11-23)
            let rules = creabim_core::masonry::rules(model);
            let carries = |id: ElementId| {
                !v.structural
                    || model.get(id).is_none_or(|e| {
                        let host = creabim_core::wrap::piece_of(e).and_then(|p| model.get(p.host));
                        creabim_core::structural::draws(model, host.unwrap_or(e), &rules)
                    })
            };
            // and of what carries only the load-bearing layers: no
            // insulation, render, plaster or floor build-up, no boards
            // wrapped round columns and lintels (George 2026-11-24, as
            // his výkres tvaru STA_002 draws its sections)
            let bearing =
                |i: &SceneItem| !v.structural || crate::structural::bearing_part(model, i);
            let items: Vec<&SceneItem> = shared
                .iter()
                .filter(|i| {
                    !i.ghost
                        && !i.is_lining()
                        && !hidden.contains(&i.id)
                        && (by_choice(i.id) || carries(i.id) && bearing(i))
                })
                .collect();
            // a trade's or the coordination section: its pipes, ducts and
            // valves whole, also where they run in a wall, a floor or a
            // ceiling (dashed there), and over the cut fills (George
            // 2026-11-30)
            let services_view = creabim_core::viewmodes::DisplayMode::of(v)
                == creabim_core::viewmodes::DisplayMode::Services;
            let is_service = |id: ElementId| {
                matches!(
                    model.get(id).map(|e| &e.kind),
                    Some(ElementKind::Pipe(_) | ElementKind::Valve(_))
                )
            };
            // its ducts and what sits on them are drawn apart, as VZT
            // drawings show them: by their outline, the insulation dashed,
            // not by their solids' edges with balls at the joints (George
            // 2026-12-05)
            let (air, items): (Vec<&SceneItem>, Vec<&SceneItem>) = if services_view {
                items
                    .into_iter()
                    .partition(|i| crate::ductsection::is_air(model, i.id))
            } else {
                (vec![], items)
            };
            let air: HashSet<ElementId> = air.iter().map(|i| i.id).collect();
            let revealed = reveal.then(|| revealable(model));
            let through = services_view.then(|| {
                model
                    .iter()
                    .filter(|e| is_service(e.id) && !air.contains(&e.id))
                    .map(|e| e.id)
                    .collect()
            });
            let mut d = section_view_revealing(
                model,
                &items,
                *start,
                *end,
                *depth,
                *cut,
                style,
                v.scale,
                revealed,
                through,
                reveal,
                &v.line.stretches(start.distance(*end)),
            );
            // the openings taken down, walled up red (George 2026-12-14)
            if v.reno == Some(creabim_core::reno::RenoView::New) {
                let infills = crate::infill::drawn(whole, &d.items);
                d.items.extend(crate::infill::section_items(
                    model,
                    &infills,
                    &items,
                    *start,
                    *end,
                    *depth,
                    *cut,
                    &v.line.stretches(start.distance(*end)),
                ));
            }
            if services_view {
                // drawn last: over the walls' and slabs' cut fills
                let (pipes, rest): (Vec<PlanItem>, Vec<PlanItem>) = std::mem::take(&mut d.items)
                    .into_iter()
                    .partition(|it| !matches!(it, PlanItem::Image { .. }) && is_service(it.id()));
                d.items = rest;
                d.items.extend(pipes);
                d.items.extend(crate::ductsection::items(
                    model,
                    &air,
                    *start,
                    *end,
                    *depth,
                    &v.line.stretches(start.distance(*end)),
                    v.scale / 1000.0,
                ));
            }
            // an elevation: its sun shadows and the surfaces its drawing
            // style colours, under everything else (George 2026-12-04:
            // the view's settings working in elevations); nothing of
            // either unless the view asks
            if !*cut {
                // of what the drawing keeps (below): a trade's ducts and
                // pipes coloured in the architect's elevation, without
                // their lines, hid the roof behind them (George
                // 2026-12-05)
                let outlets = creabim_core::viewmodes::outside_outlets(model);
                let seen: Vec<&SceneItem> = items
                    .iter()
                    .copied()
                    .filter(|i| {
                        outlets.contains(&i.id)
                            || if services_view {
                                v.coordination
                                    || v.trade.is_none_or(|t| t.shows_element(model, i.id))
                            } else {
                                !creabim_core::viewmodes::belongs_id(model, i.id)
                                    .off_building_drawing(v.fire_zones)
                                    && !is_service(i.id)
                                    && !crate::elplan::is_wiring_device(model, i.id)
                            }
                    })
                    .collect();
                let under = elevation_surfaces(
                    model,
                    &seen,
                    *start,
                    *end,
                    *depth,
                    &v.line.stretches(start.distance(*end)),
                    v.look.cues.shadows,
                    v.graphics.drawing_style,
                );
                if !under.is_empty() {
                    // over a shaded view's image, under its lines
                    let at = d
                        .items
                        .iter()
                        .take_while(|it| matches!(it, PlanItem::Image { .. }))
                        .count();
                    d.items.splice(at..at, under);
                }
            }
            // an elevation: the ETICS fire barriers under the render, their
            // edges a thin dashed line (George 2026-11-20)
            if !*cut {
                d.items
                    .extend(crate::etics::elevation_lines(model, *start, *end, *depth));
            }
            // the trades' penetrations the cut passes through, in the
            // architect's and the structural sections (George 2026-11-27)
            if *cut
                && creabim_core::viewmodes::DisplayMode::of(v)
                    != creabim_core::viewmodes::DisplayMode::Services
            {
                d.items.extend(crate::tradepen::section_items(
                    full,
                    *start,
                    *end,
                    v.scale / 1000.0,
                    v.structural,
                ));
            }
            // system lintels cut, each piece crossed: in the structural
            // sections and the architect's too (George 2026-11-25)
            if *cut {
                crate::structural::cross_system_pieces(model, &mut d.items);
            }
            // a structural section: ±0,000 dashed across (STA_002)
            if v.structural && *cut {
                if let Some(l) = crate::structural::zero_line(model, view, &d.items) {
                    d.items.push(l);
                }
            }
            // rooms washed behind the cut, from floor to ceiling
            if v.room_colours && *cut && !v.structural {
                let mut rooms = crate::rooms::section_items(model, *start, *end);
                rooms.append(&mut d.items);
                d.items = rooms;
            }
            d
        }
        creabim_core::ViewKind::Axonometric { azimuth, altitude } => {
            let crop = crate::cropbox::active(model, Some(view));
            if crop.is_empty() {
                // nothing to crop: the shared scene itself, not a copy
                let shared = crate::scene::shared_scene(full);
                let items: Vec<&SceneItem> = shared
                    .iter()
                    .filter(|i| !i.ghost && !i.is_lining() && !hidden.contains(&i.id))
                    .collect();
                axo_drawing(model, &items, *azimuth, *altitude, style, reveal, &crop)
            } else {
                axonometric_view_in(model, scene(), *azimuth, *altitude, style, reveal, &crop)
            }
        }
        creabim_core::ViewKind::Schedule { category, by_type } => {
            if let Some(kind) = category.joinery_list() {
                return Some(crate::joinerylist::drawing(view, &e.name, full, kind));
            }
            if crate::fireplan::is_legend(model, view) {
                return Some(crate::fireplan::legend(view, &e.name, model));
            }
            if *category == creabim_core::ScheduleCategory::ServicesLegend {
                return Some(crate::serviceslegend::drawing(view, &e.name, model));
            }
            if crate::excavplan::is_legend(model, view) {
                return Some(crate::excavplan::legend(view, &e.name, full));
            }
            if *category == creabim_core::ScheduleCategory::MaterialLegend {
                return Some(crate::matlegend::drawing(view, &e.name, model));
            }
            if *category == creabim_core::ScheduleCategory::FinishLegend {
                return Some(crate::finishlegend::drawing(view, &e.name, full));
            }
            if *category == creabim_core::ScheduleCategory::BuildingFigures {
                return Some(crate::sitetables::area_drawing(view, model));
            }
            if *category == creabim_core::ScheduleCategory::Identification {
                return Some(crate::sitetables::identification_drawing(view, model));
            }
            if *category == creabim_core::ScheduleCategory::FlashingTable {
                return Some(crate::flashingtable::drawing(view, &e.name, full));
            }
            if *category == creabim_core::ScheduleCategory::WaterAxonometry {
                return Some(crate::wateraxo::drawing(view, &e.name, model));
            }
            if *category == creabim_core::ScheduleCategory::HeatingScheme {
                return Some(crate::heatscheme::drawing(view, &e.name, model));
            }
            if *category == creabim_core::ScheduleCategory::DrainSections {
                return Some(crate::drainsections::drawing(view, &e.name, model));
            }
            if *category == creabim_core::ScheduleCategory::FloorBuildUps {
                return Some(crate::floorbuildup::drawing(view, &e.name, model));
            }
            if *category == creabim_core::ScheduleCategory::BoardDiagram {
                return Some(crate::boarddiagram::drawing(view, &e.name, model));
            }
            if *category == creabim_core::ScheduleCategory::RebarDetail {
                return Some(crate::rebardetail::drawing(view, model));
            }
            if *category == creabim_core::ScheduleCategory::CesspitDetail {
                return Some(crate::cesspitdetail::drawing(view, model));
            }
            if *category == creabim_core::ScheduleCategory::ShaftDetail {
                return Some(crate::shaftdetail::drawing(view, model));
            }
            if *category == creabim_core::ScheduleCategory::ChamberDetail {
                return Some(crate::tegradetail::drawing(view, model));
            }
            if *category == creabim_core::ScheduleCategory::WellDetail {
                return Some(crate::welldetail::drawing(view, model));
            }
            if *category == creabim_core::ScheduleCategory::ConnectionProfile {
                return Some(crate::profiledetail::drawing(view, model));
            }
            if *category == creabim_core::ScheduleCategory::PipeBedding {
                return Some(crate::beddingdetail::drawing(view, model));
            }
            if *category == creabim_core::ScheduleCategory::RebarList {
                return Some(crate::rebardetail::list_drawing(view, model));
            }
            if *category == creabim_core::ScheduleCategory::Documents {
                return Some(crate::doclist::drawing(view, &e.name, model));
            }
            let _ = by_type;
            let table = crate::schedule::view_table(model, view)?;
            return Some(crate::schedule::schedule_drawing(view, &e.name, &table));
        }
    };
    // system lintels belong to the masonry plan; sections show them cut
    if let creabim_core::ViewKind::Plan { level, .. } = kind {
        // with the boards round them
        let lintel = |e: &creabim_core::Element| {
            creabim_core::masonry::is_lintel(e)
                || creabim_core::wrap::piece_of(e).is_some_and(|p| {
                    model
                        .get(p.host)
                        .is_some_and(creabim_core::masonry::is_lintel)
                })
        };
        d.items
            .retain(|it| by_choice(it.id()) || !model.get(it.id()).is_some_and(lintel));
        // the structural drawing: only what carries, lintels and ring
        // beams by their positions, its own sections' marks
        let ring = |e: &creabim_core::Element| {
            creabim_core::structural::is_ring_beam(e)
                || creabim_core::wrap::piece_of(e).is_some_and(|p| {
                    model
                        .get(p.host)
                        .is_some_and(creabim_core::structural::is_ring_beam)
                })
        };
        if v.structural {
            crate::structural::keep_structure(model, &mut d.items);
            d.items.retain(|it| !model.get(it.id()).is_some_and(ring));
            // the RC beams between supports (prievlaky) are drawn by their
            // P position as the cast lintels are (plan_marks)
            d.items.retain(|it| {
                !model
                    .get(it.id())
                    .is_some_and(|e| creabim_core::structural::is_rc_beam(model, e))
            });
            crate::structural::outline_walls(model, &mut d.items);
            let mm = v.scale / 1000.0;
            d.items
                .extend(crate::structural::plan_marks(model, *level, mm));
            d.items
                .extend(crate::structural::column_marks(model, *level, mm));
            d.items.extend(crate::structural::chains(model, *level, mm));
            d.items
                .extend(crate::structural::opening_picks(model, *level));
            crate::structural::sta_lines(model, *level, &mut d.items);
        } else if v.masonry {
            d.items
                .extend(crate::masonry::plan_marks(model, *level, v.scale / 1000.0));
        }
        d.items
            .retain(|it| crate::structural::shows_mark(model, it.id(), v));
    }
    // what stands on the plot (a water meter shaft, chambers, meter
    // pillars, soakaways) in the plans chosen for it, by default the site
    // plans and the plumbing foundation plans (George 2026-11-29)
    if let creabim_core::ViewKind::Plan { cut_height, .. } = kind {
        let parent = v
            .callout
            .and_then(|c| match model.get(c.parent).map(|p| &p.kind) {
                Some(ElementKind::View(p)) => Some((c.parent, p)),
                _ => None,
            });
        let (owner, ov) = parent.unwrap_or((view, v));
        crate::siteobjects::apply(model, owner, ov, *cut_height, &mut d.items);
    }
    if reveal && v.hidden_in_colour {
        tint_hidden(model, view, kind, &mut d.items);
    }
    // a detail view shows only what is inside its callout's box
    if let Some(c) = v.callout {
        d = crate::crop::crop(&d, c.lo, c.hi);
    }
    // a section or elevation cut off below and above the heights the
    // user set, such as under the terrain (George 2026-12-04)
    if matches!(v.kind, creabim_core::ViewKind::Section { .. }) {
        d = crop_heights(model, d, v.heights);
    }
    // tag the image with its view, so viewers can keep one texture per view
    for it in &mut d.items {
        if let PlanItem::Image { id, raster, .. } = it {
            *id = view;
            if let Some(r) = std::sync::Arc::get_mut(raster) {
                r.key = view_key(view);
            }
        }
    }
    if let creabim_core::ViewKind::Section { .. } = v.kind {
        lay_out_level_heads(&mut d.items, &v.level_heads, v.scale);
    }
    // section and elevation marks in the project's family
    // (a broken or jogged section line is drawn so in any family)
    let own_lines = || {
        model
            .iter()
            .any(|e| matches!(&e.kind, ElementKind::View(s) if !s.line.is_plain()))
            .then(creabim_core::styles::MarkerParts::default)
    };
    if let (creabim_core::ViewKind::Plan { .. }, Some(parts)) = (
        &kind,
        creabim_core::styles::active_pack(model)
            .marker_parts()
            .or_else(own_lines),
    ) {
        // with each mark's text where it was dragged in this plan
        let own = match model.get(view).map(|e| &e.kind) {
            Some(ElementKind::View(own)) => Some(own),
            _ => None,
        };
        crate::markers::restyle_sections(model, own, &mut d.items, &parts, v.scale / 1000.0);
    }
    if let Some(stage) = v.reno {
        reno_colours(model, stage, &mut d.items);
        // the openings taken down, walled up red (George 2026-12-14)
        if let (
            creabim_core::reno::RenoView::New,
            creabim_core::ViewKind::Plan { level, cut_height },
        ) = (stage, &kind)
        {
            let infills = crate::infill::drawn(whole, &d.items);
            d.items.extend(crate::infill::plan_items(
                model,
                &infills,
                *level,
                *cut_height,
            ));
        }
    }
    // a site plan: the building as its outer walls only, filled grey
    if let creabim_core::ViewKind::Plan { level, cut_height } = kind {
        if v.graphics.range.from_above && v.graphics.range.footprint {
            // retaining walls by their stems, not with the footings the
            // ground covers; fences seen from above, uncut
            let is_retaining = |id: ElementId| {
                matches!(
                    model.get(id).map(|e| &e.kind),
                    Some(ElementKind::RetainingWall(_) | ElementKind::Fence(_))
                )
            };
            let mut retaining: Vec<ElementId> = vec![];
            d.items.retain(|it| {
                let id = it.id();
                if !is_retaining(id) {
                    return true;
                }
                if !retaining.contains(&id) {
                    retaining.push(id);
                }
                false
            });
            for e in retaining.iter().filter_map(|id| model.get(*id)) {
                let mut items = match &e.kind {
                    ElementKind::RetainingWall(w) => crate::retaining::site_items(model, e, w),
                    ElementKind::Fence(f) => crate::fence::site_items(model, e, f),
                    _ => continue,
                };
                crate::plan::category_pens(model, &mut items, &v.graphics);
                d.items.append(&mut items);
            }
            d.items
                .retain(|it| by_choice(it.id()) || !crate::sitefoot::hides(model, it.id()));
            // the buildings that stand there already, on whichever level
            // they were outlined (George 2026-12-30)
            d.items.retain(|it| !is_existing_building(model, it.id()));
            d.items.extend(crate::existing::site_items(model));
            d.items
                .extend(crate::sitefoot::footprint(model, *level, *cut_height));
        } else if v.graphics.range.from_above {
            crate::roofplan::apply(model, &mut d.items, v.structural);
            // the gutters and downpipes by their own outlines (their
            // swept surfaces read as a black band at 1:100), their marks,
            // and which way each gutter run falls
            d.items.retain(|it| {
                !matches!(
                    model.get(it.id()).map(|e| &e.kind),
                    Some(creabim_core::ElementKind::Flashing(_))
                )
            });
            // their way to the facade from the whole model: a roof plan
            // that hides the walls still draws a downpipe's offset to them
            if creabim_core::viewmodes::DisplayMode::of(v)
                == creabim_core::viewmodes::DisplayMode::Services
            {
                // a trade's roof: the sheet metal's outlines without the
                // architect's marks (K-2) and fall arrows; the downpipes
                // a plumbing drawing draws as its rainwater stacks
                // (George 2026-12-13, his ZTI roof sample)
                let rain = v
                    .trade
                    .is_none_or(|t| t.shows(creabim_core::mep::SystemKind::Storm));
                for e in full.iter() {
                    if let ElementKind::Flashing(f) = &e.kind {
                        if rain
                            && matches!(f.item, creabim_core::flashing::FlashingItem::Downpipe(_))
                        {
                            continue;
                        }
                        d.items
                            .extend(crate::flashing::plan_items(full, e, f, f64::INFINITY));
                    }
                }
            } else {
                d.items.extend(crate::flashing::roof_plan(full, v.scale));
            }
        }
    }
    // the roof framing drawing: a blind plan with the krov or the trusses
    // in the lines of the office's A-05 (George 2026-12-06)
    if let creabim_core::ViewKind::Plan { .. } = kind {
        if v.graphics.range.roof_framing && v.callout.is_none() {
            crate::krovplan::apply(model, full, v, &mut d.items);
        }
    }
    // what the table of drawing kinds leaves out of such a drawing, and a
    // gutter the view hides
    if !(undrawn.is_empty() && hidden.is_empty()) {
        d.items.retain(|it| {
            let id = it.id();
            !undrawn.contains(&id)
                && !(hidden.contains(&id)
                    && matches!(
                        full.get(id).map(|e| &e.kind),
                        Some(ElementKind::Flashing(_))
                    ))
        });
    }
    // the earthworks, the building pit and the platforms, in the
    // excavation plan (which other drawing shows them, and the terrain, is
    // in the table of drawing kinds)
    if let creabim_core::ViewKind::Plan { cut_height, .. } = kind {
        if v.graphics.range.excavation {
            d.items
                .retain(|it| !crate::sitefoot::is_earthwork(model, it.id()));
            // whatever level they stand on (the view leaves out what it
            // hides)
            for e in model
                .iter()
                .filter(|e| crate::sitefoot::is_earthwork(model, e.id))
            {
                d.items
                    .extend(crate::parts::plan_items(model, e, *cut_height));
            }
            crate::excavplan::apply(model, full, v, &mut d.items);
        }
    }
    // utility networks and the site's symbols: each network dashed with
    // its symbols and code, each symbol in place of its sketch (which
    // drawing shows them is in the table of drawing kinds)
    if matches!(kind, creabim_core::ViewKind::Plan { .. }) && v.graphics.range.is_site() {
        crate::netlines::net_lines(model, &mut d.items, v.scale / 1000.0);
        crate::turningplan::turning_lines(model, &mut d.items, v.scale / 1000.0);
        crate::roadplan::road_lines(model, &mut d.items, v.scale / 1000.0);
        if !v
            .hidden
            .hides_category(creabim_core::visibility::Category::Pipes)
        {
            crate::netlines::ground_lines(model, &mut d.items, v.scale / 1000.0);
        }
    } else if matches!(kind, creabim_core::ViewKind::Plan { .. }) {
        crate::netlines::net_lines(model, &mut d.items, v.scale / 1000.0);
    }
    // pipes, ducts and wiring are the trades' to draw: the architect's
    // plans, sections and elevations leave them out, whatever the view
    // shows by category (the site plan keeps its connections)
    let services = creabim_core::viewmodes::DisplayMode::of(v)
        == creabim_core::viewmodes::DisplayMode::Services;
    let site = v.graphics.range.is_site();
    // but the pipes' outlets to the open air, an exhaust hood or a vent
    // head, are seen on the building: every elevation shows them (George
    // 2026-12-05)
    let outlets = if outside_view(kind) {
        creabim_core::viewmodes::outside_outlets(model)
    } else {
        HashSet::new()
    };
    // what a trade draws belongs to its drawings alone: the architect's
    // and the structural engineer's leave out every trade's pipes, ducts,
    // terminals and devices, its underfloor heating and its marks, and
    // keep the building, its sanitary ware and the plant (heat pumps,
    // boilers, heat recovery units…) (George 2026-11-27)
    if !services && !site {
        d.items.retain(|it| {
            outlets.contains(&it.id())
                || by_choice(it.id())
                || !creabim_core::viewmodes::belongs_id(model, it.id())
                    .off_building_drawing(v.fire_zones)
        });
    }
    // one trade's drawing, plan, section or 3D, leaves out the other
    // trades' (only the coordination and all the trades' show them all)
    if services && !v.coordination {
        if let Some(trade) = v.trade {
            d.items.retain(|it| {
                outlets.contains(&it.id())
                    || by_choice(it.id())
                    || trade.shows_element(model, it.id())
            });
        }
    }
    if v.hidden
        .hides_category(creabim_core::visibility::Category::Pipes)
        || (!services && !site)
    {
        let hides_pipes = v
            .hidden
            .hides_category(creabim_core::visibility::Category::Pipes);
        d.items.retain(|it| {
            by_choice(it.id())
                || (!hides_pipes && outlets.contains(&it.id()))
                || !matches!(
                    model.get(it.id()).map(|e| &e.kind),
                    Some(ElementKind::Pipe(_) | ElementKind::Valve(_))
                ) && !crate::elplan::is_wiring_device(model, it.id())
        });
    }
    // but the holes the trades' pipes make through walls, slabs, ceilings
    // and roofs are taken over into the architect's and the structural
    // engineer's plans, and the pipes' ends standing out of the roof into
    // the roof plan (George 2026-11-25)
    // a trade's roof plan: the other trades' pipes and hoods standing out
    // of the roof too (George 2026-12-05: the exhaust hood in the ZTI
    // roof)
    // a trade's roof plan shows of its own pipes only those standing out
    // of the roof (the vent stacks with their heads), not the storeys'
    // under it (George 2026-12-13: the ZTI roof drew every pipe of the
    // ground floor)
    if services && !site && !v.coordination && v.graphics.range.from_above {
        if let (creabim_core::ViewKind::Plan { .. }, Some(_)) = (kind, v.trade) {
            let out: HashSet<ElementId> = model
                .iter()
                .filter_map(|e| match &e.kind {
                    ElementKind::Pipe(p)
                        if p.start.truncate().distance(p.end.truncate()) < 1e-6 =>
                    {
                        let z = model.level(p.level).map_or(0.0, |l| l.elevation);
                        let top = p.start.truncate().extend(z + p.start.z.max(p.end.z));
                        creabim_core::roofmetal::over_roof(full, top).then_some(e.id)
                    }
                    _ => None,
                })
                .collect();
            d.items
                .retain(|it| match model.get(it.id()).map(|e| &e.kind) {
                    Some(ElementKind::Pipe(_)) => out.contains(&it.id()),
                    Some(ElementKind::Valve(x)) => out.contains(&x.pipe),
                    _ => true,
                });
        }
    }
    if services && !site && !v.coordination && v.graphics.range.from_above {
        if let (creabim_core::ViewKind::Plan { .. }, Some(trade)) = (kind, v.trade) {
            d.items.extend(crate::tradepen::roof_items(
                full,
                v.scale / 1000.0,
                |pipe| !trade.shows_element(model, pipe),
            ));
        }
    }
    if !services && !site {
        if let creabim_core::ViewKind::Plan { level, cut_height } = kind {
            let mm = v.scale / 1000.0;
            if v.graphics.range.from_above {
                d.items
                    .extend(crate::tradepen::roof_items(full, mm, |_| true));
            } else if v.ceiling_plan {
                d.items
                    .extend(crate::tradepen::ceiling_plan_items(full, *level, mm));
            } else if !v.graphics.range.excavation {
                // from the whole model: the view hides the pipes (the
                // excavation plan is of the time before them)
                d.items.extend(crate::tradepen::plan_items(
                    full,
                    view,
                    *level,
                    *cut_height,
                    mm,
                    v.structural,
                ));
            }
        }
    }
    // a services drawing shows its pipes as lines, each in its system's
    // colour and line type
    if matches!(kind, creabim_core::ViewKind::Plan { .. })
        && creabim_core::viewmodes::DisplayMode::of(v)
            == creabim_core::viewmodes::DisplayMode::Services
    {
        // one trade's drawing leaves the other trades' pipes out
        if let Some(trade) = v.trade {
            d.items
                .retain(|it| by_choice(it.id()) || trade.shows_element(model, it.id()));
            // and marks only the connectors of its own media: a heat
            // pump in ZTI its water and waste, in VYK its heating
            // (George 2026-11-23)
            if !v.coordination {
                d.items.retain(|it| {
                    crate::objects::marked_connector(model, it)
                        .is_none_or(|k| trade.shows(k.system()))
                });
            }
        }
        // nor does it draw where one floor meets another: the floors'
        // edges seen under the cut (George 2026-11-22)
        d.items.retain(|it| {
            !(matches!(
                it,
                PlanItem::Line {
                    pen: crate::plan::Pen::Projection,
                    ..
                } | PlanItem::Polygon {
                    pen: crate::plan::Pen::Projection,
                    ..
                }
            ) && matches!(
                model.get(it.id()).map(|e| &e.kind),
                Some(ElementKind::Slab(_))
            ))
        });
        let heating = v
            .trade
            .is_none_or(|t| t == creabim_core::viewmodes::Trade::Heating);
        let plumbing = v
            .trade
            .is_none_or(|t| t == creabim_core::viewmodes::Trade::Plumbing);
        // the downpipes are drawn as the plumbing's rainwater stacks
        // (below), not as the architect's sheet metal
        if plumbing {
            d.items.retain(|it| {
                !matches!(
                    model.get(it.id()).map(|e| &e.kind),
                    Some(ElementKind::Flashing(f))
                        if matches!(f.item, creabim_core::flashing::FlashingItem::Downpipe(_))
                )
            });
        }
        let mut seen = std::collections::HashSet::new();
        let mut lines = vec![];
        let mut pipes = vec![];
        // the devices on the ducts, numbered as the legend lists them
        let positions = crate::mep::air_positions(model);
        let flows = crate::mep::air_flows(model);
        // a scheme: a line a pipe, a symbol a valve, 2 mm long on paper
        // at every scale unless the view says otherwise (George
        // 2026-12-04: smaller); in space: the pipes' true widths, the
        // valves' bodies
        let spatial = v.spatial;
        let half = v
            .valve_mm
            .unwrap_or(creabim_core::VALVE_MM)
            .clamp(1.0, 10.0)
            / 2.0
            * v.scale
            / 1000.0;
        // where the runs change size: a solid triangle 2 mm long, 1.2 mm
        // wide on paper, in the pipe's colour (George 2026-12-02)
        let reds = if spatial {
            vec![]
        } else {
            creabim_services::fittings::run_reductions(model)
        };
        // where a pipe goes over to another material: "Spoj šroubením",
        // 2.4 mm tall on paper (George 2026-12-03)
        let transitions: Vec<creabim_services::fittings::Fitting> = if spatial {
            vec![]
        } else {
            creabim_services::fittings::derive(model)
                .into_iter()
                .filter(|f| f.kind == creabim_services::fittings::FittingKind::Transition)
                .collect()
        };
        // the drains' fittings wider than D50: sockets, reducers,
        // branches and their marks (George 2026-12-09)
        let drains = if spatial {
            vec![]
        } else {
            creabim_services::fittings::drain_nodes(model)
        };
        let mut fitting_labels = vec![];
        let mut symbols: Vec<&creabim_core::Element> = vec![];
        d.items.retain(|it| {
            let Some(e) = model.get(it.id()) else {
                return true;
            };
            match &e.kind {
                ElementKind::Pipe(p) => {
                    if seen.insert(e.id) {
                        // ducts as VZT drawings show them, always: their
                        // outline in true size, in their system's colour
                        // (George 2026-11-25)
                        if !spatial && p.kind().is_air() {
                            lines.extend(crate::mep::duct_plan(
                                model,
                                e,
                                p,
                                flows.get(&e.id).copied(),
                                v.scale / 1000.0,
                            ));
                        } else if !spatial {
                            // a drain's line stops at the sockets of its
                            // fittings (George 2026-12-09)
                            let mut own = crate::mep::pipe_line(model, e, p);
                            crate::mep::trim_drain_lines(
                                &mut own,
                                &drains,
                                e.id,
                                v.scale / 1000.0,
                            );
                            lines.extend(own);
                            let rgb = if v.coordination {
                                creabim_core::viewmodes::Trade::of_system(p.kind()).colour()
                            } else {
                                crate::mep::color_in(model, e.id, p)
                            };
                            lines.extend(crate::mep::reducer_marks(
                                e.id,
                                &reds,
                                2.0 * v.scale / 1000.0,
                                1.2 * v.scale / 1000.0,
                                rgb,
                            ));
                            lines.extend(crate::mep::transition_marks(
                                model,
                                e.id,
                                &transitions,
                                2.4 * v.scale / 1000.0,
                                rgb,
                            ));
                            let (m, l) = crate::mep::drain_fitting_marks(
                                &drains,
                                e.id,
                                &v.label_moves,
                                v.scale / 1000.0,
                                rgb,
                                !v.fitting_bare,
                            );
                            lines.extend(m);
                            fitting_labels.extend(l);
                        }
                        pipes.push(e);
                    }
                    spatial
                }
                ElementKind::Valve(x) => {
                    if seen.insert(e.id) {
                        // a drain accessory's product beside it
                        // (George 2026-12-09)
                        if !spatial {
                            fitting_labels.extend(crate::mep::drain_valve_label(
                                model,
                                e,
                                x,
                                &v.label_moves,
                                v.scale / 1000.0,
                                !v.fitting_bare,
                                v.graphics.range.from_above,
                            ));
                        }
                        if spatial {
                            lines.extend(crate::valves::valve_plan_spatial(model, e, x));
                        } else {
                            // placed below, apart from the others
                            symbols.push(e);
                        }
                        // drawn by its tag where it has one in this view
                        let tagged = model.iter().any(|t| {
                            matches!(&t.kind, ElementKind::Tag(t) if t.view == view && t.host == e.id && !t.ufh)
                        });
                        if let Some(n) = positions
                            .iter()
                            .find(|p| p.valves.contains(&e.id))
                            .filter(|_| !tagged)
                        {
                            lines.extend(crate::mep::air_mark(
                                model,
                                e,
                                x,
                                &n.label(),
                                v.scale / 1000.0,
                            ));
                        }
                        // a terminal's air: "+90 m3/h" supply, "-90 m3/h"
                        // extract, as George's sample VZT drawings write it
                        if let (true, Some(q), Some(pipe)) =
                            (x.is_air_terminal(), x.flow_m3h, x.host(model))
                        {
                            let mm = v.scale / 1000.0;
                            let sign = if x.kind == "vyustP" { "+" } else { "-" };
                            lines.push(PlanItem::Text {
                                id: e.id,
                                at: x.at(pipe).truncate() + DVec2::new(0.0, -4.5) * mm,
                                text: format!("{sign}{} m3/h", q.round()),
                                size: 2.5,
                                align: crate::paper::Anchor::Middle,
                                mm,
                                rgb: Some(crate::mep::color(pipe)),
                                bold: false,
                            });
                        }
                    }
                    false
                }
                _ => true,
            }
        });
        // the fixtures' connections stay seen and free to draw to: no
        // valve symbol over them, and their marks drawn over the valves
        // (George 2026-12-04: the basins' drains hidden under the water
        // valves)
        let conns: Vec<DVec2> = d
            .items
            .iter()
            .filter_map(|it| match it {
                PlanItem::Arc { center, radius, .. }
                    if (*radius - crate::objects::CONNECTOR_MARK).abs() < 1e-9 =>
                {
                    Some(*center)
                }
                _ => None,
            })
            .collect();
        lines.extend(crate::valves::scheme_symbols(
            model,
            &symbols,
            half,
            v.scale / 1000.0,
            v.coordination,
            !v.valve_bare,
            &conns,
        ));
        // a riser's way on out of this storey into another level: an
        // arrow up, down or both through its circle, one for each
        // system's riser in its place, turned off the pipes leaving it
        // (George 2026-12-12/13)
        // the sizes written at the pipes, worked out here so the arrows
        // keep clear of them
        let size_labels = crate::mep::pipe_labels(model, &pipes, v.scale / 1000.0, Some(view));
        let mut written: Vec<PlanItem> = fitting_labels.clone();
        // drawn over the labels, so a label never hides one
        let mut stack_arrows: Vec<PlanItem> = vec![];
        written.extend(size_labels.iter().cloned());
        let mut rain_items: Vec<PlanItem> = vec![];
        if let creabim_core::ViewKind::Plan { level, .. } = kind {
            let storeys = crate::mep::Storeys::new(model);
            // the downpipes as the rainwater stacks, their marks "D3-110"
            // (George 2026-12-13)
            let feet = if plumbing && !spatial {
                crate::rainplan::feet(model)
            } else {
                vec![]
            };
            let mm = v.scale / 1000.0;
            let rgb = crate::rainplan::colour();
            for f in &feet {
                match crate::rainplan::role(model, &storeys, *level, v.graphics.range.from_above, f)
                {
                    Some(crate::rainplan::Role::Roof) => {
                        let (f, steps) = f.from_above();
                        rain_items.extend(crate::rainplan::roof_items(
                            &f,
                            &written,
                            &v.label_moves,
                            rgb,
                            mm,
                        ));
                        rain_items.extend(crate::rainplan::step_items(&f, &steps, rgb));
                    }
                    Some(role) => {
                        // one going its own way stands elsewhere in each
                        // storey
                        let (f, steps) = if f.way.is_empty() {
                            (f.clone(), vec![])
                        } else {
                            let lo = creabim_core::members::elevation(model, *level);
                            let hi = storeys
                                .levels()
                                .iter()
                                .map(|s| s.1)
                                .filter(|z| *z > lo + 1e-6)
                                .fold(f64::MAX, f64::min);
                            f.in_storey(lo, hi)
                        };
                        rain_items.extend(crate::rainplan::step_items(&f, &steps, rgb));
                        let f = &f;
                        // the ways the rainwater pipes leave its foot
                        let along: Vec<DVec2> = pipes
                            .iter()
                            .filter_map(|e| match &e.kind {
                                ElementKind::Pipe(p)
                                    if p.kind() == creabim_core::mep::SystemKind::Storm =>
                                {
                                    let (a, b) = (p.start.truncate(), p.end.truncate());
                                    if a.distance(b) < 1e-6 {
                                        None
                                    } else if a.distance(f.foot) < crate::rainplan::REACH {
                                        Some((b - a).normalize())
                                    } else if b.distance(f.foot) < crate::rainplan::REACH {
                                        Some((a - b).normalize())
                                    } else {
                                        None
                                    }
                                }
                                _ => None,
                            })
                            .collect();
                        rain_items.extend(crate::rainplan::storey_items(
                            f,
                            role,
                            &along,
                            &written,
                            &v.label_moves,
                            rgb,
                            mm,
                        ));
                    }
                    None => {}
                }
            }
            // the lying pipes of the plan, flat
            let lying: Vec<(DVec2, DVec2)> = pipes
                .iter()
                .filter_map(|e| match &e.kind {
                    ElementKind::Pipe(p) => {
                        let (a, b) = (p.start.truncate(), p.end.truncate());
                        (a.distance(b) > 1e-6).then_some((a, b))
                    }
                    _ => None,
                })
                .collect();
            // a rainwater riser drawn at a downpipe's foot: its arrows are
            // the downpipe's
            let mut done: Vec<(creabim_core::mep::SystemKind, DVec2)> = feet
                .iter()
                .map(|f| (creabim_core::mep::SystemKind::Storm, f.foot))
                .collect();
            for e in &pipes {
                let ElementKind::Pipe(p) = &e.kind else {
                    continue;
                };
                let at = p.start.truncate();
                if at.distance(p.end.truncate()) > 1e-6
                    || done
                        .iter()
                        .any(|(k, q)| *k == p.kind() && q.distance(at) < 0.01)
                {
                    continue;
                }
                // the ways the lying pipes leave its place
                let near = 0.03 + p.outer_mm / 2000.0;
                let mut along = vec![];
                for (a, b) in &lying {
                    let d = (*b - *a).normalize();
                    let t = (at - *a).dot(d).clamp(0.0, a.distance(*b));
                    if (*a + d * t).distance(at) > near {
                        continue;
                    }
                    if at.distance(*a) > near {
                        along.push(-d);
                    }
                    if at.distance(*b) > near {
                        along.push(d);
                    }
                }
                let arrows = crate::mep::stack_arrows(
                    model,
                    &storeys,
                    e,
                    p,
                    *level,
                    &along,
                    &written,
                    spatial,
                    v.scale / 1000.0,
                );
                if !arrows.is_empty() {
                    done.push((p.kind(), at));
                    stack_arrows.extend(arrows);
                }
            }
        }
        d.items.extend(lines);
        let (marks, rest): (Vec<PlanItem>, Vec<PlanItem>) = std::mem::take(&mut d.items)
            .into_iter()
            .partition(|it| crate::objects::marked_connector(model, it).is_some());
        d.items = rest;
        d.items.extend(marks);
        // and writes their sizes at them
        d.items.extend(size_labels);
        d.items.extend(fitting_labels);
        d.items.extend(stack_arrows);
        d.items.extend(rain_items);
        // and the sanitary fixtures' marks beside them, as its legend
        // lists them (WC, U, S...), unless a fixture is tagged already
        let mm = v.scale / 1000.0;
        let tagged: std::collections::HashSet<ElementId> = model
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Tag(t) if t.view == view && !t.ufh => Some(t.host),
                _ => None,
            })
            .collect();
        let look = crate::annotation::TextLook {
            size: 3.0,
            rgb: Some(crate::mep::LABEL_GREEN),
            ..Default::default()
        };
        let mut marks = vec![];
        // a heat pump's indoor unit "T.Č." in the plumber's drawing and
        // the heating one's (its cylinder and condensate are water's,
        // George 2026-11-23)
        if plumbing || heating {
            for e in model.iter() {
                let ElementKind::Object(o) = &e.kind else {
                    continue;
                };
                if tagged.contains(&e.id)
                    || !creabim_core::objects::type_of(model, e)
                        .is_some_and(creabim_core::objects::is_heat_pump_indoor)
                {
                    continue;
                }
                let pts: Vec<DVec2> = d
                    .items
                    .iter()
                    .filter(|it| it.id() == e.id)
                    .flat_map(|it| it.extent())
                    .collect();
                let Some(first) = pts.first().copied() else {
                    continue;
                };
                let (lo, hi) = pts
                    .iter()
                    .fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
                let text = "T.Č.".to_string();
                // in its outline, which is wide enough
                let at = (lo + hi) / 2.0 + o.mark.unwrap_or(DVec2::ZERO);
                marks.push(PlanItem::Annotation {
                    id: e.id,
                    item: Box::new(crate::annotation::Annotation {
                        shape: crate::annotation::Shape::Along { at, angle: 0.0 },
                        text,
                        look,
                        mm,
                    }),
                });
            }
        }
        for row in creabim_services::fixturespec::legend(model, None) {
            for id in row.fixtures {
                // sanitary fixtures are marked in the plumber's drawing
                if !plumbing || tagged.contains(&id) {
                    continue;
                }
                let pts: Vec<DVec2> = d
                    .items
                    .iter()
                    .filter(|it| it.id() == id)
                    .flat_map(|it| it.extent())
                    .collect();
                let Some(first) = pts.first().copied() else {
                    continue;
                };
                let (lo, hi) = pts
                    .iter()
                    .fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
                let w = look.width(&row.spec.mark);
                // beside it, or where it was dragged to from there
                let moved = match model.get(id).map(|e| &e.kind) {
                    Some(ElementKind::Object(o)) => o.mark.unwrap_or(DVec2::ZERO),
                    _ => DVec2::ZERO,
                };
                // dragged away it stands alone, with no leader to its
                // fixture (George 2026-11-23)
                let at = DVec2::new(lo.x - (w / 2.0 + 1.5) * mm, (lo.y + hi.y) / 2.0) + moved;
                marks.push(PlanItem::Annotation {
                    id,
                    item: Box::new(crate::annotation::Annotation {
                        shape: crate::annotation::Shape::Along { at, angle: 0.0 },
                        text: row.spec.mark.clone(),
                        look,
                        mm,
                    }),
                });
            }
        }
        d.items.extend(marks);
        // the electrician's: small devices readable, each with its
        // circuit written at it
        if v.trade == Some(creabim_core::viewmodes::Trade::Electrical) {
            // a fan on its duct over the ceiling, a pump, past the plan's range:
            // the electrician feeds it from this storey, so it is drawn
            if let creabim_core::ViewKind::Plan { level, .. } = &kind {
                for e in model.iter() {
                    let ElementKind::Valve(x) = &e.kind else {
                        continue;
                    };
                    if creabim_core::electrical::is_powered(&x.kind)
                        && x.host(model).is_some_and(|p| p.level == *level)
                        && !d.items.iter().any(|it| it.id() == e.id)
                    {
                        d.items.extend(crate::valves::valve_plan(model, e, x));
                    }
                }
            }
            crate::elplan::enlarge(model, &mut d.items, mm);
            let marks = crate::elplan::marks(model, &d.items, mm);
            d.items.extend(marks);
            if let (creabim_core::ViewKind::Plan { level, .. }, false) = (&kind, v.ceiling_plan) {
                let mut wires = crate::elplan::wiring(model, *level, mm);
                wires.extend(crate::elplan::bonding(model, *level, mm));
                // under the symbols
                wires.append(&mut d.items);
                d.items = wires;
            }
        }
        // the pipes the underfloor heating's design lays are drawn in
        // plan by its own drawing below, not as pipes
        if matches!(kind, creabim_core::ViewKind::Plan { .. }) {
            d.items.retain(|it| {
                !model.get(it.id()).is_some_and(|e| {
                    creabim_core::mep::is_ufh(e) && matches!(e.kind, ElementKind::Pipe(_))
                })
            });
        }
        // underfloor heating: the loops' supply red, their return blue
        // and dashed, each room's circuits written in it
        if let (creabim_core::ViewKind::Plan { level, .. }, false, true) =
            (&kind, v.ceiling_plan, heating)
        {
            let heated = |id: ElementId| {
                matches!(model.get(id).map(|e| &e.kind),
                    Some(ElementKind::Room(r)) if r.ufh.is_some())
            };
            d.items
                .retain(|it| !(matches!(it, PlanItem::Line { .. }) && heated(it.id())));
            // the yellow of the transit areas under everything, the
            // devices standing in them (a heat pump's indoor unit) seen
            // (George 2026-11-29)
            let (under, over): (Vec<PlanItem>, Vec<PlanItem>) = crate::heatplan::items(
                model,
                *level,
                Some(view),
                mm,
            )
            .into_iter()
            .partition(
                |it| matches!(it, PlanItem::Shade { rgb, .. } if *rgb == crate::heatplan::TRANSIT),
            );
            d.items.splice(0..0, under);
            d.items.extend(over);
        }
    }
    // a plan that shows the fire zones shows the fire-dangerous space
    // about the building too
    if v.fire_zones && matches!(kind, creabim_core::ViewKind::Plan { .. }) {
        // the sides' typed distances as strips; worked out by the fire
        // safety calculation, its spaces as the norm draws them (George
        // 2026-12-15), unless the view draws them anyway
        if crate::firezones::distances_by_hand(model) {
            d.items
                .extend(crate::firezones::distance_items(model, v.scale / 1000.0));
        } else if let (false, creabim_core::ViewKind::Plan { level, .. }) = (v.fire_distances, kind)
        {
            d.items.extend(crate::firedistance::items(
                model,
                *level,
                None,
                v.scale / 1000.0,
            ));
        }
        // and the pipes through its fire walls and ceilings, with the
        // fire resistance their seals need (decree 94/2004 § 40)
        if let creabim_core::ViewKind::Plan { level, .. } = kind {
            d.items
                .extend(crate::firepen::plan_items(full, *level, v.scale / 1000.0));
            // the zones' boundaries and codes, what the walls must resist
            // and the escape routes (the PBS drawing, George 2026-12-04)
            d.items.extend(crate::fireplan::items(
                model,
                view,
                *level,
                v.scale / 1000.0,
            ));
        }
    }
    // the fire-dangerous space in front of each opening of the level
    if let (true, creabim_core::ViewKind::Plan { level, .. }) = (v.fire_distances, kind) {
        d.items.extend(crate::firedistance::items(
            model,
            *level,
            None,
            v.scale / 1000.0,
        ));
    }
    // the statics' load areas, and the share of each support
    if let (true, creabim_core::ViewKind::Plan { level, .. }) = (v.load_areas, kind) {
        d.items.extend(crate::statics::plan_items(
            full,
            *level,
            v.scale / 1000.0,
            !v.truss_reactions,
        ));
    }
    d.items
        .extend(crate::annotate::annotations_of(model, full, view, v));
    // the roof trusses' support reactions, for the statics engineer
    // (George 2026-12-12), clear of the
    // annotations' texts
    if v.truss_reactions && matches!(kind, creabim_core::ViewKind::Plan { .. }) {
        let r = crate::statics::reaction_items(full, view, v.scale / 1000.0, &d.items);
        d.items.extend(r);
    }
    if !hidden.is_empty() {
        // a dimension to a penetration's centre is kept on its pipe, which
        // the architect's plan hides: drawn from the whole model
        let on_pipe = |p: &creabim_core::HostPoint| {
            p.host.is_some_and(|h| {
                hidden.contains(&h)
                    && matches!(full.get(h).map(|e| &e.kind), Some(ElementKind::Pipe(_)))
            })
        };
        for e in full.iter() {
            if let ElementKind::Dimension(dim) = &e.kind {
                if dim.view == view
                    && dim.kind.is_linear()
                    && !hidden.contains(&e.id)
                    && (on_pipe(&dim.a) || on_pipe(&dim.b) || dim.mids.iter().any(on_pipe))
                {
                    d.items
                        .extend(crate::annotate::linear_items(full, v, e.id, dim));
                }
            }
        }
        d.items.retain(|it| !hidden.contains(&it.id()));
    }
    // a plan's names, notes and tags moved off lines and each other
    if matches!(kind, creabim_core::ViewKind::Plan { .. }) {
        // (and an object's name written in its symbol, "Práčka", "T.Č.
        // vonkajšia", which stays inside its outline)
        let square = |id| {
            matches!(model.get(id).map(|e| &e.kind),
                Some(ElementKind::Tag(t)) if !t.material
                    && crate::annotate::tag_normal(model, v, t).is_some())
                // a penetration's label stays where it was dragged
                || matches!(full.get(id).map(|e| &e.kind),
                    Some(ElementKind::Tag(t)) if crate::tradepen::is_label_tag(full, t))
                || matches!(model.get(id).map(|e| &e.kind), Some(ElementKind::Object(_)))
                // a figure's number stands by its box
                || matches!(model.get(id).map(|e| &e.kind),
                    Some(ElementKind::Tag(t)) if t.underside && crate::excavplan::is_plan(v))
        };
        crate::declutter::place_labels_but(&mut d.items, v.scale / 1000.0, &square);
    }
    // the text of a stretch too short for it goes beside the stretch
    crate::annotate::place_dimension_texts(&mut d.items, v.scale / 1000.0);
    // dimension lines whose style says so break where tags and notes
    // finally sit
    crate::annotate::break_dimensions(&mut d.items, v.scale / 1000.0);
    // what is set to show and has no lines in such a drawing: its real
    // outline, so nothing set to show is missing without a word
    let mut real = Drawing {
        items: crate::statedraw::outlines(model, v, kind, &own, &d.items),
    };
    if !real.items.is_empty() {
        if let Some(c) = v.callout {
            real = crate::crop::crop(&real, c.lo, c.hi);
        }
        d.items.append(&mut real.items);
    }
    apply_drawing_style(model, &mut d.items, v.graphics.drawing_style);
    // the ground under cut hatches; a renovation stage keeps its own
    if v.reno.is_none() {
        apply_hatch_ground(
            model,
            &mut d.items,
            v.graphics.drawing_style,
            v.graphics.hatch_ground,
        );
    }
    // roofs seen from above, under a plan's cut: the colour styles wash
    // them in their material's colour too (MU33: a roof plan stayed white,
    // its roofs never being cut)
    {
        use creabim_core::graphics::DrawingStyle as S;
        let style = v.graphics.drawing_style;
        if let (
            creabim_core::ViewKind::Plan { level, cut_height },
            S::MaterialColour | S::ColourHatch | S::ColourWash,
        ) = (&v.kind, style)
        {
            let z0 = model.level(*level).map_or(0.0, |l| l.elevation);
            let cut = z0 + cut_height;
            let mut under: Vec<(f64, PlanItem)> = vec![];
            for e in model.iter() {
                let ElementKind::Roof(r) = &e.kind else {
                    continue;
                };
                let base = model.level(r.level).map_or(0.0, |l| l.elevation) + r.base_offset;
                if base < z0 - 0.5 || base + r.peak() > cut || hidden.contains(&e.id) {
                    continue;
                }
                let rgb = creabim_core::material_of(model, e)
                    .map(|(_, m)| m.color)
                    .or_else(|| {
                        let (_, a) = creabim_core::assembly::assembly_of(model, e)?;
                        match &model.get(a.layers.first()?.material?)?.kind {
                            ElementKind::Material(m) => Some(m.color),
                            _ => None,
                        }
                    })
                    .unwrap_or([0.6, 0.6, 0.6]);
                let rgb = if style == S::ColourWash {
                    rgb.map(|c| c + (1.0 - c) * 0.55)
                } else {
                    rgb.map(|c| c + (1.0 - c) * 0.25)
                };
                under.push((
                    base + r.peak(),
                    PlanItem::Shade {
                        id: e.id,
                        points: r.eave_outline(),
                        rgb,
                    },
                ));
            }
            // the lower first, so a higher roof covers it (MU34: the
            // green roof, lower, was drawn over the slate)
            under.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut under: Vec<PlanItem> = under.into_iter().map(|u| u.1).collect();
            if !under.is_empty() {
                under.append(&mut d.items);
                d.items = under;
            }
        }
    }
    // the elements' own fills under their lines, and the states set not
    // to be drawn left out (George 2026-12-21)
    let looks = crate::looks::state_looks(model, v);
    if !looks.is_empty() {
        let mut fills = Drawing {
            items: crate::statedraw::fills(model, v, kind, &d.items, &looks),
        };
        if let Some(c) = v.callout {
            fills = crate::crop::crop(&fills, c.lo, c.hi);
        }
        if matches!(v.kind, creabim_core::ViewKind::Section { .. }) {
            fills = crop_heights(model, fills, v.heights);
        }
        crate::statedraw::lay_under(&mut d.items, fills.items);
        crate::statedraw::leave_out(&mut d.items, &looks);
    }
    // elements redrawn by hand in this view: their own lines out, the
    // drawing in their place (George 2026-12-21)
    crate::redraw::stand_in(full, model, view, &mut d.items);
    if let Some(items) = view_underlay {
        splice_underlay(&mut d.items, items);
    }
    // an elevation: the numbers of its surface finishes, when their
    // legend stands on a sheet with it (George 2026-12-24)
    if crate::finishlegend::is_elevation(v) {
        let marks = crate::finishlegend::marks(whole, view, v.scale / 1000.0, &d.items);
        d.items.extend(marks);
    }
    Some(d)
}

/// Lay an underlay's lines into a plan's: under its linework but over
/// its fills, so a footing's or a slab's doesn't hide them.
fn splice_underlay(items: &mut Vec<PlanItem>, under: Vec<PlanItem>) {
    let at = items
        .iter()
        .rposition(|it| {
            matches!(
                it,
                PlanItem::Fill { .. }
                    | PlanItem::Tint { .. }
                    | PlanItem::Shade { .. }
                    | PlanItem::Room { .. }
            )
        })
        .map_or(0, |i| i + 1);
    items.splice(at..at, under);
}

/// Is a view of this kind one looking at the building from outside, an
/// elevation, where the pipes' outlets to the open air show whoever's
/// they are ([`creabim_core::viewmodes::outside_outlets`])?
fn outside_view(kind: &creabim_core::ViewKind) -> bool {
    matches!(kind, creabim_core::ViewKind::Section { cut: false, .. })
}

/// What an elevation fills under its lines: the surfaces as its drawing
/// style colours them (the colour styles in their materials' colours,
/// the grey wash in an even light grey; the others leave the paper
/// white, as before) and the sun's shadows on them when its cues have
/// shadows. Nothing at all for an elevation asking for neither.
#[allow(clippy::too_many_arguments)]
pub fn elevation_surfaces<S: std::borrow::Borrow<SceneItem> + Sync>(
    model: &Model,
    scene: &[S],
    start: DVec2,
    end: DVec2,
    depth: f64,
    stretches: &[(f64, f64, f64)],
    shadows: Option<creabim_core::styles::Shadows>,
    style: creabim_core::graphics::DrawingStyle,
) -> Vec<PlanItem> {
    use crate::sunshade::{SunLight, SurfaceFill};
    use creabim_core::graphics::DrawingStyle as S;
    // as the plans' roofs seen from above wash them (MU33)
    let fill = match style {
        S::MaterialColour | S::ColourHatch => SurfaceFill::Material { wash: 0.25 },
        S::ColourWash => SurfaceFill::Material { wash: 0.55 },
        S::GreyWash => SurfaceFill::Even([0.86, 0.86, 0.85]),
        S::Technical | S::Poche | S::Clean => SurfaceFill::None,
    };
    let sun = shadows.map(|s| SunLight::of(&s));
    if sun.is_none() && fill == SurfaceFill::None {
        return vec![];
    }
    // the terrain casts no shadow, and none falls under it
    let ground =
        |id: ElementId| matches!(model.get(id).map(|e| &e.kind), Some(ElementKind::Site(_)));
    let frame = SectionFrame::new(start, end, depth);
    let mut out = vec![];
    for &(from, to, aside) in stretches {
        let frame = SectionFrame {
            origin: frame.origin + frame.look * aside,
            ..frame
        };
        let project = |p: DVec3| frame.project(p);
        out.extend(crate::sunshade::surfaces(
            scene,
            &ground,
            &project,
            frame.depth,
            Some((from, to)),
            sun,
            fill,
        ));
    }
    out
}

/// The ground under the hatches of what is cut (George 2026-11-20: very
/// light grey or the paper's colour in an ordinary drawing): fills with a
/// pattern and no colour of their own get `ground`'s, solid and empty ones
/// stay as they are.
pub fn apply_hatch_ground(
    model: &Model,
    items: &mut [PlanItem],
    style: creabim_core::graphics::DrawingStyle,
    ground: creabim_core::graphics::HatchGround,
) {
    use creabim_core::graphics::DrawingStyle as S;
    let Some(c) = ground.rgb() else { return };
    if !matches!(style, S::Technical | S::ColourHatch) {
        return;
    }
    for it in items.iter_mut() {
        if drafted_fill(model, it.id()) {
            continue;
        }
        if let PlanItem::Fill {
            hatch,
            rgb: rgb @ None,
            ..
        } = it
        {
            if !matches!(
                hatch,
                creabim_core::Hatch::Solid | creabim_core::Hatch::Empty
            ) {
                *rgb = Some(c);
            }
        }
    }
}

/// Is `id` a drafted fill (Výplň, George 2026-12-18)? Its hatch and
/// background are what was chosen for it, whatever the view's style.
/// One redrawing an element's cut on paper white follows the style, as
/// the cut it stands for would.
fn drafted_fill(model: &Model, id: ElementId) -> bool {
    matches!(model.get(id).map(|e| &e.kind),
        Some(ElementKind::Detail(d)) if matches!(d.kind, creabim_core::DetailKind::Fill(_))
            && !crate::redraw::follows_style(d))
}

/// A view's drawing style over its cut fills (A4-11); drafted fills keep
/// their own look.
pub fn apply_drawing_style(
    model: &Model,
    items: &mut Vec<PlanItem>,
    style: creabim_core::graphics::DrawingStyle,
) {
    use creabim_core::graphics::DrawingStyle as S;
    match style {
        // only Colour and hatch keeps the materials' colours under hatches
        S::Technical => {
            for it in items.iter_mut() {
                if drafted_fill(model, it.id()) {
                    continue;
                }
                if let PlanItem::Fill { rgb, .. } = it {
                    *rgb = None;
                }
            }
        }
        S::ColourHatch => {
            for it in items.iter_mut() {
                if drafted_fill(model, it.id()) {
                    continue;
                }
                if let PlanItem::Fill { rgb: Some(c), .. } = it {
                    // a touch lighter, so the hatch reads over it
                    *c = c.map(|v| v + (1.0 - v) * 0.2);
                }
            }
        }
        S::Clean => {
            items.retain(|it| !matches!(it, PlanItem::Fill { .. }) || drafted_fill(model, it.id()))
        }
        S::Poche | S::MaterialColour | S::ColourWash | S::GreyWash => {
            for it in items.iter_mut() {
                let PlanItem::Fill {
                    id,
                    points,
                    rgb: own,
                    ..
                } = it
                else {
                    continue;
                };
                if drafted_fill(model, *id) {
                    continue;
                }
                let own = *own;
                let wash = |c: [f32; 3]| c.map(|v| v + (1.0 - v) * 0.55);
                let rgb = match style {
                    S::Poche => [0.12, 0.12, 0.13],
                    S::GreyWash => [0.86, 0.86, 0.85],
                    // the layer's own material first (MU32: a layered wall
                    // took its core's colour throughout)
                    _ if own.is_some() => own.unwrap_or_default(),
                    _ => model
                        .get(*id)
                        .and_then(|e| {
                            creabim_core::material_of(model, e)
                                .map(|(_, m)| m.color)
                                // a layered element: its structure's
                                .or_else(|| {
                                    let (_, a) = creabim_core::assembly::assembly_of(model, e)?;
                                    let i = (0..a.layers.len()).find(|i| a.is_core(*i))?;
                                    match &model.get(a.layers[i].material?)?.kind {
                                        ElementKind::Material(m) => Some(m.color),
                                        _ => None,
                                    }
                                })
                        })
                        .unwrap_or([0.75, 0.75, 0.75]),
                };
                let rgb = if style == S::ColourWash {
                    wash(rgb)
                } else {
                    rgb
                };
                *it = PlanItem::Shade {
                    id: *id,
                    points: std::mem::take(points),
                    rgb,
                };
            }
        }
    }
}

/// Wash the elements a drawing shows hidden inside others (those with
/// dashed lines in `items`) in their material colours, over what hides
/// them and under their dashed lines: each piece as the outline of what
/// of it the view sees.
fn tint_hidden(
    model: &Model,
    view: ElementId,
    kind: &creabim_core::ViewKind,
    items: &mut Vec<PlanItem>,
) {
    let revealable = revealable(model);
    let hidden: HashSet<ElementId> = items
        .iter()
        .filter_map(|it| match it {
            PlanItem::Line {
                id,
                pen: Pen::Hidden,
                ..
            } if revealable.contains(id) => Some(*id),
            _ => None,
        })
        // what holds others is only dashed where it runs into its
        // neighbours (a wall's end in the next wall), not hidden inside
        .filter(|id| {
            !matches!(
                model.get(*id).map(|e| &e.kind),
                Some(ElementKind::Wall(_) | ElementKind::Slab(_) | ElementKind::Roof(_))
            )
        })
        .collect();
    if hidden.is_empty() {
        return;
    }
    let mut scene = crate::scene::drawn_scene(model);
    scene.retain(|s| hidden.contains(&s.id));
    let tints = match kind {
        creabim_core::ViewKind::Plan { level, cut_height } => {
            let z = model.level(*level).map_or(0.0, |l| l.elevation) + cut_height;
            // from the cut down to a metre under the level
            let project = |p: DVec3| DVec3::new(p.x, p.y, z - p.z);
            outlines(&scene, &project, cut_height + 1.0, None)
        }
        creabim_core::ViewKind::Section {
            start, end, depth, ..
        } => {
            let frame = SectionFrame::new(*start, *end, *depth);
            let project = |p: DVec3| frame.project(p);
            outlines(&scene, &project, frame.depth, Some((0.0, frame.length)))
        }
        creabim_core::ViewKind::Axonometric { azimuth, altitude } => {
            // tinted as cropped, like the rest of the drawing
            let crop = crate::cropbox::active(model, Some(view));
            crate::cropbox::crop_scene(model, &mut scene, &crop);
            let frame = AxoFrame::new(model, *azimuth, *altitude);
            let project = |p: DVec3| frame.project(p);
            outlines(&scene, &project, frame.radius * 2.0, None)
        }
        creabim_core::ViewKind::Schedule { .. } => vec![],
    };
    // under the dashed lines, over everything else
    let (dashed, rest): (Vec<PlanItem>, Vec<PlanItem>) =
        std::mem::take(items).into_iter().partition(
            |it| matches!(it, PlanItem::Line { pen: Pen::Hidden, id, .. } if hidden.contains(id)),
        );
    *items = rest;
    items.extend(tints);
    items.extend(dashed);
}

/// The outline (convex hull) of each scene item seen through `project`,
/// within `0..=depth` and, with `crop`, `x` in that range, as tints in the
/// item's colour.
fn outlines(
    scene: &[SceneItem],
    project: &dyn Fn(DVec3) -> DVec3,
    depth: f64,
    crop: Option<(f64, f64)>,
) -> Vec<PlanItem> {
    let mut out = Vec::new();
    for s in scene {
        let mut pts = Vec::new();
        for t in s.mesh.indices.chunks(3) {
            let p = |i: u32| project(Vec3::from(s.mesh.positions[i as usize]).as_dvec3());
            for tri in clip_triangle([p(t[0]), p(t[1]), p(t[2])], depth) {
                pts.extend(tri.iter().map(|q| DVec2::new(q.x, q.y)));
            }
        }
        let mut hull = convex_hull(pts);
        if let Some((x0, x1)) = crop {
            hull = crate::crop::clip_polygon(&hull, DVec2::new(x0, -1e9), DVec2::new(x1, 1e9));
        }
        if hull.len() >= 3 {
            out.push(PlanItem::Tint {
                id: s.id,
                points: hull,
                rgb: s.color,
            });
        }
    }
    out
}

/// The convex hull of `pts`, counter-clockwise (Andrew's monotone chain).
fn convex_hull(mut pts: Vec<DVec2>) -> Vec<DVec2> {
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    pts.dedup_by(|a, b| a.distance_squared(*b) < 1e-14);
    if pts.len() < 3 {
        return pts;
    }
    let cross = |o: DVec2, a: DVec2, b: DVec2| (a - o).perp_dot(b - o);
    let chain = |pts: &mut dyn Iterator<Item = DVec2>| {
        let mut h: Vec<DVec2> = Vec::new();
        for p in pts {
            while h.len() >= 2 && cross(h[h.len() - 2], h[h.len() - 1], p) <= 1e-12 {
                h.pop();
            }
            h.push(p);
        }
        h.pop();
        h
    };
    let mut hull = chain(&mut pts.iter().copied());
    hull.extend(chain(&mut pts.iter().rev().copied()));
    hull
}

fn view_key(view: ElementId) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    view.hash(&mut h);
    h.finish()
}

pub(crate) fn extents(faces: &Faces, crop: Option<(f64, f64)>) -> (DVec2, DVec2) {
    let mut lo = DVec2::splat(f64::MAX);
    let mut hi = DVec2::splat(f64::MIN);
    for (_, _, tris) in faces {
        for t in tris {
            for p in t {
                lo = lo.min(p.truncate());
                hi = hi.max(p.truncate());
            }
        }
    }
    if let Some((x0, x1)) = crop {
        (lo.x, hi.x) = (x0, x1);
    }
    if lo.x > hi.x || lo.y > hi.y {
        (lo, hi) = (DVec2::ZERO, DVec2::ONE);
    }
    (lo - DVec2::splat(0.1), hi + DVec2::splat(0.1))
}

/// Keep the part of a triangle with `0 <= d <= depth` (d = z component).
/// [`clip_triangle`] onto the end of `out`, without the allocation for a
/// triangle wholly inside the depth (as most are).
fn clip_triangle_into(tri: [DVec3; 3], depth: f64, out: &mut Vec<[DVec3; 3]>) {
    // the tests clip_triangle makes, so the same triangles come through
    if tri.iter().all(|p| p.z >= 0.0 && -p.z >= -depth) {
        out.push(tri);
    } else {
        out.extend(clip_triangle(tri, depth));
    }
}

fn clip_triangle(tri: [DVec3; 3], depth: f64) -> Vec<[DVec3; 3]> {
    let mut poly: Vec<DVec3> = tri.to_vec();
    for (sign, limit) in [(1.0, 0.0), (-1.0, -depth)] {
        // keep points with sign * d >= limit
        let inside = |p: &DVec3| sign * p.z >= limit;
        let mut out = Vec::with_capacity(poly.len() + 2);
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            if inside(&a) {
                out.push(a);
            }
            if inside(&a) != inside(&b) {
                let t = (limit - sign * a.z) / (sign * (b.z - a.z));
                out.push(a + (b - a) * t);
            }
        }
        poly = out;
        if poly.len() < 3 {
            return vec![];
        }
    }
    (1..poly.len() - 1)
        .map(|i| [poly[0], poly[i], poly[i + 1]])
        .collect()
}

fn clip_segment(a: DVec3, b: DVec3, near: f64, far: f64) -> Option<(DVec3, DVec3)> {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let dz = b.z - a.z;
    for (num, den) in [(a.z - near, -dz), (far - a.z, dz)] {
        // constraint: num + t * (-den) >= 0  rewritten per Liang–Barsky
        if den.abs() < 1e-12 {
            if num < 0.0 {
                return None;
            }
        } else {
            let t = num / den;
            if den > 0.0 {
                t1 = t1.min(t);
            } else {
                t0 = t0.max(t);
            }
        }
    }
    (t0 <= t1).then(|| (a + (b - a) * t0, a + (b - a) * t1))
}

fn crop_along(a: DVec3, b: DVec3, lo: f64, hi: f64) -> Option<(DVec3, DVec3)> {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let dx = b.x - a.x;
    if dx.abs() < 1e-12 {
        return (a.x >= lo && a.x <= hi).then_some((a, b));
    }
    let (ta, tb) = ((lo - a.x) / dx, (hi - a.x) / dx);
    t0 = t0.max(ta.min(tb));
    t1 = t1.min(ta.max(tb));
    (t0 <= t1).then(|| (a + (b - a) * t0, a + (b - a) * t1))
}

/// Edges where the surface creases, plus open boundaries. Coplanar
/// triangulation edges inside a flat face are skipped.
pub fn feature_edges(item: &SceneItem) -> Vec<(DVec3, DVec3)> {
    feature_edges_over(item, 0.995)
}

/// [`feature_edges`] for a view looking along `view`: a seam between faces
/// meeting at under 8° (a curved wall's facets) draws only where it is
/// the outline, one face turned to the viewer and the other away.
pub fn feature_edges_seen(item: &SceneItem, view: Vec3) -> Vec<(DVec3, DVec3)> {
    let soft = 8f32.to_radians().cos();
    edges_where(item, |ns| {
        ns.len() == 1
            || ns.iter().any(|a| ns.iter().any(|b| a.dot(*b) < soft))
            || ns.iter().any(|a| {
                ns.iter()
                    .any(|b| a.dot(*b) < 0.9999 && (a.dot(view) > 0.0) != (b.dot(view) > 0.0))
            })
    })
}

/// A round thing's edges seen looking along `view`: its sharp edges (a
/// square's corners, a sheet's rim, its ends) and its outline, not an
/// open end (a downpipe's top, hidden in the gutter's sheet), never the seams between the facets of its round nor the
/// mitres where it bends (drawn only in part, they showed as ticks).
///
/// A face seen edge on (a gutter running away from the viewer, the sides
/// of a downpipe) counts as turned neither way: its edges against the
/// faces turned to the viewer are the outline, so the round's profile
/// draws where the gutter turns a corner, and a downpipe's outline does
/// not come and go with the sign of a rounding error.
pub fn outline_edges_seen(item: &SceneItem, view: Vec3) -> Vec<(DVec3, DVec3)> {
    let sharp = 70f32.to_radians().cos();
    let view = view.normalize_or_zero();
    let side = |n: &Vec3| {
        let d = n.dot(view);
        if d > 1e-3 {
            1
        } else if d < -1e-3 {
            -1
        } else {
            0
        }
    };
    edges_where(item, |ns| {
        ns.iter().any(|a| ns.iter().any(|b| a.dot(*b) < sharp))
            || ns
                .iter()
                .any(|a| ns.iter().any(|b| a.dot(*b) < 0.9999 && side(a) != side(b)))
    })
}

/// [`feature_edges`] with its own crease: faces meeting at more than
/// `acos(cos)` keep their edge. A sweep along a curve uses a wider one
/// (25°), so the seams between its segments don't draw as ribs (MU23).
pub fn feature_edges_over(item: &SceneItem, cos: f32) -> Vec<(DVec3, DVec3)> {
    edges_where(item, |ns| {
        ns.len() == 1 || ns.iter().any(|a| ns.iter().any(|b| a.dot(*b) < cos))
    })
}

/// One edge of a mesh with the normals of the faces meeting on it.
struct Edge {
    a: DVec3,
    b: DVec3,
    normals: Box<[Vec3]>,
}

/// Every mesh's edges, by its shape: found once, then each view only
/// picks those it draws (half a million edges for a 13-storey block,
/// found again for every section and elevation, and in no fixed order).
static EDGES: std::sync::Mutex<Option<HashMap<u128, std::sync::Arc<Vec<Edge>>>>> =
    std::sync::Mutex::new(None);

fn mesh_edges(item: &SceneItem) -> std::sync::Arc<Vec<Edge>> {
    let key = crate::scene::mesh_key(&item.mesh);
    if let Some(e) = EDGES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashMap::new)
        .get(&key)
    {
        return e.clone();
    }
    let edges = std::sync::Arc::new(find_edges(&item.mesh));
    let mut cache = EDGES.lock().unwrap_or_else(|e| e.into_inner());
    let cache = cache.get_or_insert_with(HashMap::new);
    if cache.len() > 20_000 {
        cache.clear();
    }
    cache.insert(key, edges.clone());
    edges
}

fn find_edges(m: &crate::mesh::TriMesh) -> Vec<Edge> {
    let key = |p: [f32; 3]| {
        let q = |v: f32| (v as f64 * 1e4).round() as i64;
        (q(p[0]), q(p[1]), q(p[2]))
    };
    type Key = (i64, i64, i64);
    let mut edges: HashMap<(Key, Key), (DVec3, DVec3, Vec<Vec3>)> = HashMap::new();
    for t in m.indices.chunks(3) {
        let n = Vec3::from(m.normals[t[0] as usize]);
        for k in 0..3 {
            let (pa, pb) = (
                m.positions[t[k] as usize],
                m.positions[t[(k + 1) % 3] as usize],
            );
            let (ka, kb) = (key(pa), key(pb));
            if ka == kb {
                continue;
            }
            let id = if ka < kb { (ka, kb) } else { (kb, ka) };
            edges
                .entry(id)
                .or_insert_with(|| (Vec3::from(pa).as_dvec3(), Vec3::from(pb).as_dvec3(), vec![]))
                .2
                .push(n);
        }
    }
    mend_t_junctions(&mut edges, key);
    // in a fixed order, so drawings come out the same every time
    let mut out: Vec<((Key, Key), Edge)> = edges
        .into_iter()
        .map(|(k, (a, b, ns))| {
            (
                k,
                Edge {
                    a,
                    b,
                    normals: ns.into_boxed_slice(),
                },
            )
        })
        .collect();
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|(_, e)| e).collect()
}

/// Where a corner of one face lies on the edge of another (a T-junction:
/// a hip roof's face triangulated to a valley's end on its neighbour's
/// edge), the long edge has one face on each of its parts, and each part
/// counted as an open boundary and drew a line across the flat roof
/// (George 2026-11-24). The edges with one face are split at the corners
/// of the others lying on them, and the parts met from both sides take
/// both faces.
fn mend_t_junctions<K: Copy + Ord + std::hash::Hash>(
    edges: &mut HashMap<(K, K), (DVec3, DVec3, Vec<Vec3>)>,
    key: impl Fn([f32; 3]) -> K,
) {
    let mut open: Vec<(K, K)> = edges
        .iter()
        .filter(|(_, e)| e.2.len() == 1)
        .map(|(k, _)| *k)
        .collect();
    // in a fixed order: which part of an edge comes first gives it its
    // direction, and the drawing its dashes
    open.sort_unstable();
    // a closed solid has none; an open surface (terrain) may have very
    // many, and is left as it is
    if open.len() < 3 || open.len() > 4000 {
        return;
    }
    let ends: Vec<DVec3> = open
        .iter()
        .flat_map(|k| {
            let e = &edges[k];
            [e.0, e.1]
        })
        .collect();
    let mut split = vec![];
    for k in &open {
        let (a, b, ns) = edges[k].clone();
        let d = b - a;
        let len2 = d.length_squared();
        if len2 < 1e-12 {
            continue;
        }
        let mut ts: Vec<f64> = ends
            .iter()
            .filter_map(|p| {
                let t = (*p - a).dot(d) / len2;
                (t > 1e-6 && t < 1.0 - 1e-6 && (a + d * t).distance(*p) < 1e-4).then_some(t)
            })
            .collect();
        if ts.is_empty() {
            continue;
        }
        ts.sort_by(|x, y| x.total_cmp(y));
        ts.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
        split.push((*k, a, b, ns, ts));
    }
    for (k, a, b, ns, ts) in split {
        edges.remove(&k);
        let mut prev = a;
        for t in ts.into_iter().chain([1.0]) {
            let q = if t >= 1.0 { b } else { a + (b - a) * t };
            let as32 = |v: DVec3| [v.x as f32, v.y as f32, v.z as f32];
            let (ka, kb) = (key(as32(prev)), key(as32(q)));
            if ka != kb {
                let id = if ka < kb { (ka, kb) } else { (kb, ka) };
                edges
                    .entry(id)
                    .or_insert_with(|| (prev, q, vec![]))
                    .2
                    .extend(ns.iter().copied());
            }
            prev = q;
        }
    }
}

/// The mesh's edges whose faces' normals pass `keep`.
fn edges_where(item: &SceneItem, keep: impl Fn(&[Vec3]) -> bool) -> Vec<(DVec3, DVec3)> {
    mesh_edges(item)
        .iter()
        .filter(|e| keep(&e.normals))
        .map(|e| (e.a, e.b))
        .collect()
}

/// Mesh corners nearer the section's plane than this lie on it: a face on
/// the line (a section drawn snapped to a door's jamb) has its corners a
/// float's rounding either side of it, and sliced as they came it showed
/// as a wedge (George 2026-11-22). On the plane, a corner counts as before
/// it, so what stands on the line from beyond is cut whole.
const ON_PLANE: f64 = 1e-5;

/// Closed outlines where the plane d = 0 slices an element's mesh, in drawing coordinates.
pub(crate) fn cut_loops(item: &SceneItem, frame: &SectionFrame) -> Vec<Vec<DVec2>> {
    let m = &item.mesh;
    let mut segs: Vec<(DVec2, DVec2)> = Vec::new();
    for t in m.indices.chunks(3) {
        let p: Vec<DVec3> = t
            .iter()
            .map(|&i| {
                let q = frame.project(Vec3::from(m.positions[i as usize]).as_dvec3());
                let z = if q.z.abs() < ON_PLANE { 0.0 } else { q.z };
                DVec3::new(q.x, q.y, z)
            })
            .collect();
        let mut hits = Vec::new();
        for k in 0..3 {
            let (a, b) = (p[k], p[(k + 1) % 3]);
            if (a.z > 0.0) != (b.z > 0.0) {
                let s = a.z / (a.z - b.z);
                let q = a + (b - a) * s;
                hits.push(DVec2::new(q.x, q.y));
            }
        }
        if hits.len() == 2 && hits[0].distance(hits[1]) > 1e-9 {
            segs.push((hits[0], hits[1]));
        }
    }
    chain(cancel_doubled(segs))
}

/// A cut's segments less the stretches two faces of the mesh cover
/// together: a solid built of pieces left standing against each other
/// (the gravel under a floor, its pieces meeting under the slabs' joints)
/// has walls inside it, two faces back to back, and their cut drew as
/// an outline across the fill (George 2026-12-09, Rez G). Along each
/// line, what an even number of segments covers is inside the solid;
/// what an odd number covers stays.
fn cancel_doubled(segs: Vec<(DVec2, DVec2)>) -> Vec<(DVec2, DVec2)> {
    // meshes are stored in f32: two faces back to back cut a few tenths
    // of a micrometre apart
    const ON: f64 = 2e-5;
    // the segments by the line they lie on: its direction (pointing
    // right, or up) and its distance from the origin
    let dirs: Vec<DVec2> = segs
        .iter()
        .map(|(a, b)| {
            let d = (*b - *a).normalize_or_zero();
            if d.x < -1e-9 || (d.x.abs() <= 1e-9 && d.y < 0.0) {
                -d
            } else {
                d
            }
        })
        .collect();
    let mut order: Vec<(f64, f64, usize)> = segs
        .iter()
        .enumerate()
        // (+ 0.0: a -0.0 would sort apart from 0.0)
        .map(|(i, (a, _))| (dirs[i].y.atan2(dirs[i].x) + 0.0, a.perp_dot(dirs[i]), i))
        .collect();
    order.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.total_cmp(&y.1)));
    let mut lines: Vec<Vec<usize>> = vec![];
    let mut last: Option<(f64, f64)> = None;
    for (angle, off, i) in order {
        match (last, lines.last_mut()) {
            (Some((la, lo)), Some(g)) if (angle - la).abs() < 1e-6 && (off - lo).abs() < ON => {
                g.push(i)
            }
            _ => lines.push(vec![i]),
        }
        last = Some((angle, off));
    }
    if lines.iter().all(|g| g.len() < 2) {
        return segs;
    }
    let mut drop = vec![false; segs.len()];
    let mut add = vec![];
    for group in lines.iter().filter(|g| g.len() > 1) {
        let d = dirs[group[0]];
        let o = segs[group[0]].0;
        let span = |i: usize| {
            let (a, b) = segs[i];
            let (ta, tb) = ((a - o).dot(d), (b - o).dot(d));
            (ta.min(tb), ta.max(tb))
        };
        let spans: Vec<(f64, f64)> = group.iter().map(|&i| span(i)).collect();
        // nothing on this line overlapping: it stays as it is
        let overlap = spans.iter().enumerate().any(|(k, s)| {
            spans
                .iter()
                .skip(k + 1)
                .any(|t| s.0 < t.1 - ON && t.0 < s.1 - ON)
        });
        if !overlap {
            continue;
        }
        let mut ts: Vec<f64> = spans.iter().flat_map(|s| [s.0, s.1]).collect();
        ts.sort_by(f64::total_cmp);
        ts.dedup_by(|x, y| (*x - *y).abs() < ON);
        for w in ts.windows(2) {
            let mid = (w[0] + w[1]) / 2.0;
            let n = spans.iter().filter(|s| s.0 < mid && mid < s.1).count();
            if n % 2 == 1 {
                add.push((o + d * w[0], o + d * w[1]));
            }
        }
        for &i in group {
            drop[i] = true;
        }
    }
    segs.into_iter()
        .enumerate()
        .filter(|(i, _)| !drop[*i])
        .map(|(_, s)| s)
        .chain(add)
        .collect()
}

/// The part of `poly` on the side of `x = at` that `side` (1 or -1)
/// points to.
fn clip_x(poly: &[DVec2], at: f64, side: f64) -> Vec<DVec2> {
    let inside = |p: DVec2| (p.x - at) * side >= 0.0;
    let mut out = Vec::new();
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if inside(a) {
            out.push(a);
        }
        if inside(a) != inside(b) {
            let t = (at - a.x) / (b.x - a.x);
            out.push(a + (b - a) * t);
        }
    }
    out
}

/// Join segments that share endpoints into loops. A cut through a mesh
/// that boolean cuts left with T-junctions and slivers (a ceiling's
/// layers where the partitions and the other ceiling cut them) leaves
/// gaps in its outline: the open runs are joined end to end, the
/// shortest gap first, so a gap is bridged by the run that continues
/// it, never closed by a slanted line across the layer (George
/// 2026-11-25).
fn chain(mut segs: Vec<(DVec2, DVec2)>) -> Vec<Vec<DVec2>> {
    let close = |a: DVec2, b: DVec2| a.distance(b) < 1e-6;
    let mut loops = Vec::new();
    let mut open: Vec<Vec<DVec2>> = Vec::new();
    while let Some((a, b)) = segs.pop() {
        let mut pts = vec![a, b];
        let mut closed = false;
        // on from the end, then back from the start
        for _ in 0..2 {
            loop {
                let end = *pts.last().expect("non-empty");
                let Some(i) = segs
                    .iter()
                    .position(|(p, q)| close(*p, end) || close(*q, end))
                else {
                    break;
                };
                let (p, q) = segs.swap_remove(i);
                let next = if close(p, end) { q } else { p };
                if close(next, pts[0]) {
                    closed = true;
                    break;
                }
                pts.push(next);
            }
            if closed {
                break;
            }
            pts.reverse();
        }
        if closed {
            loops.push(pts);
        } else {
            open.push(pts);
        }
    }
    loops.extend(join_open(open));
    let mut loops: Vec<Vec<DVec2>> = loops.into_iter().map(simplify).collect();
    loops.retain(|l| l.len() >= 3);
    loops
}

/// Open runs joined into loops: always the shortest gap first, between
/// two runs' ends or a run's own two ends (which closes it).
fn join_open(mut open: Vec<Vec<DVec2>>) -> Vec<Vec<DVec2>> {
    let mut loops = Vec::new();
    while !open.is_empty() {
        // (gap, run, its end (true) or start, other run, its end or start)
        let mut best: Option<(f64, usize, bool, usize, bool)> = None;
        let ends: Vec<[(bool, DVec2); 2]> = open
            .iter()
            .map(|r| [(false, r[0]), (true, *r.last().expect("run"))])
            .collect();
        for (i, &ends_i) in ends.iter().enumerate() {
            let own = ends_i[0].1.distance(ends_i[1].1);
            if best.is_none_or(|b| own < b.0) {
                best = Some((own, i, true, i, false));
            }
            for (j, &ends_j) in ends.iter().enumerate().skip(i + 1) {
                for (ei, pi) in ends_i {
                    for (ej, pj) in ends_j {
                        let d = pi.distance(pj);
                        if best.is_none_or(|b| d < b.0) {
                            best = Some((d, i, ei, j, ej));
                        }
                    }
                }
            }
        }
        let Some((_, i, ei, j, ej)) = best else {
            break;
        };
        if i == j {
            loops.push(open.swap_remove(i));
            continue;
        }
        // run i ends where run j starts
        let mut b = open.swap_remove(j.max(i));
        let mut a = open.swap_remove(j.min(i));
        if j < i {
            std::mem::swap(&mut a, &mut b);
        }
        if !ei {
            a.reverse();
        }
        if ej {
            b.reverse();
        }
        if a.last().expect("run").distance(b[0]) < 1e-6 {
            b.remove(0);
        }
        a.extend(b);
        open.push(a);
    }
    loops
}

/// Drop points that sit on a straight line between their neighbours.
fn simplify(pts: Vec<DVec2>) -> Vec<DVec2> {
    let n = pts.len();
    if n < 4 {
        return pts;
    }
    (0..n)
        .filter(|&i| {
            let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            (b - a).perp_dot(c - b).abs() > 1e-9 * (b - a).length().max(1.0)
        })
        .map(|i| pts[i])
        .collect()
}

/// Every scene item's triangles seen through `project`, clipped to the
/// view's depth.
pub(crate) fn project_faces<S: std::borrow::Borrow<SceneItem> + Sync>(
    scene: &[S],
    project: &(dyn Fn(DVec3) -> DVec3 + Sync),
    depth: f64,
) -> Faces {
    par_map(scene, |_, s| {
        let s: &SceneItem = s.borrow();
        let mut tris = Vec::with_capacity(s.mesh.indices.len() / 3);
        for t in s.mesh.indices.chunks(3) {
            let p = |i: u32| project(Vec3::from(s.mesh.positions[i as usize]).as_dvec3());
            clip_triangle_into([p(t[0]), p(t[1]), p(t[2])], depth, &mut tris);
        }
        (s.id, s.color, tris)
    })
}

/// `f` over `items` on every core, the results in `items`' order.
fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(usize, &T) -> R + Sync) -> Vec<R> {
    let n = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 16);
    if n == 1 || items.len() < 32 {
        return items.iter().enumerate().map(|(i, t)| f(i, t)).collect();
    }
    // more pieces than cores, as some elements have far more edges
    let size = items.len().div_ceil(n * 4);
    let f = &f;
    std::thread::scope(|scope| {
        let pieces: Vec<_> = items
            .chunks(size)
            .enumerate()
            .map(|(k, chunk)| {
                scope.spawn(move || {
                    crate::prio::background();
                    chunk
                        .iter()
                        .enumerate()
                        .map(|(j, t)| f(k * size + j, t))
                        .collect::<Vec<R>>()
                })
            })
            .collect();
        pieces
            .into_iter()
            .flat_map(|p| p.join().expect("a drawing worker panicked"))
            .collect()
    })
}

/// How many rows each band of a depth buffer `h` rows high gets: one band
/// per core, up to 16.
pub(crate) fn band_rows(h: usize) -> usize {
    let n = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 16);
    h.div_ceil(n).max(1)
}

/// `floor` and `ceil` without the library call they make on a processor
/// with no rounding instruction (x86-64 before SSE 4.1, which the release
/// builds target): ten per cent of a drawing went on them. The same value
/// for every input whose result is cast to a whole number.
trait Round {
    fn ffloor(self) -> f64;
    fn fceil(self) -> f64;
}

impl Round for f64 {
    #[inline(always)]
    fn ffloor(self) -> f64 {
        if self.is_nan() || self.abs() >= 4.0e15 {
            return self.floor(); // NaN, infinite or huge
        }
        let i = self as i64 as f64;
        if i > self {
            i - 1.0
        } else {
            i
        }
    }

    #[inline(always)]
    fn fceil(self) -> f64 {
        if self.is_nan() || self.abs() >= 4.0e15 {
            return self.ceil();
        }
        let i = self as i64 as f64;
        if i < self {
            i + 1.0
        } else {
            i
        }
    }
}

/// Call `f` with each cell (index into a `w` wide grid `h` high) of rows
/// `rows` that triangle `t` (in cells, depth in z) covers, and its depth
/// there. Each cell is tested exactly as a scan of the triangle's whole
/// box would; a row is only walked over the span the triangle can reach
/// on it (worked out with two cells to spare).
pub(crate) fn cover_rows(
    t: &[DVec3; 3],
    w: usize,
    h: usize,
    rows: std::ops::Range<usize>,
    mut f: impl FnMut(usize, f32),
) {
    let [a, b, c] = *t;
    let area = (b - a).truncate().perp_dot((c - a).truncate());
    if area.abs() < 1e-12 {
        return; // seen edge-on
    }
    let x0 = a.x.min(b.x).min(c.x).ffloor().max(0.0) as usize;
    let x1 = (a.x.max(b.x).max(c.x).fceil() as usize).min(w - 1);
    let y0 = a.y.min(b.y).min(c.y).ffloor().max(0.0) as usize;
    let y1 = (a.y.max(b.y).max(c.y).fceil() as usize).min(h - 1);
    let (ylo, yhi) = (y0.max(rows.start), y1.min(rows.end.saturating_sub(1)));
    if x0 > x1 || ylo > yhi || rows.is_empty() {
        return;
    }
    // each weight along a row is s + k * px: px >= or <= a bound
    let edges = [(c - b, b), (a - c, c), (b - a, a)];
    for y in ylo..=yhi {
        let py = y as f64 + 0.5;
        let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
        for (u, q) in edges {
            let k = -u.y / area;
            let s0 = (u.x * (py - q.y) + u.y * q.x) / area;
            if k > 1e-12 {
                lo = lo.max(-s0 / k);
            } else if k < -1e-12 {
                hi = hi.min(-s0 / k);
            }
        }
        let xs = ((lo - 0.5).ffloor() - 2.0).max(x0 as f64);
        let xe = ((hi - 0.5).fceil() + 2.0).min(x1 as f64);
        if xs.is_nan() || xe.is_nan() || xs > xe {
            continue;
        }
        for x in xs as usize..=xe as usize {
            let p = glam::DVec2::new(x as f64 + 0.5, py);
            let w0 = (c - b).truncate().perp_dot(p - b.truncate()) / area;
            let w1 = (a - c).truncate().perp_dot(p - c.truncate()) / area;
            let w2 = 1.0 - w0 - w1;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            let d = (w0 * a.z + w1 * b.z + w2 * c.z) as f32;
            f(y * w + x, d);
        }
    }
}

/// The furthest depth in each 8 × 8 block of a band of a depth buffer,
/// worked out again only for blocks drawn in since: to tell at a glance
/// that a triangle or an element lies wholly behind what is drawn.
struct Tiles {
    w: usize,
    h: usize,
    across: usize,
    far: Vec<f32>,
    stale: Vec<bool>,
}

const TILE: usize = 8;

impl Tiles {
    fn new(w: usize, h: usize) -> Self {
        let across = w.div_ceil(TILE);
        let n = across * h.div_ceil(TILE);
        Self {
            w,
            h,
            across,
            far: vec![f32::INFINITY; n],
            stale: vec![false; n],
        }
    }

    /// Mark the blocks over cells `xs` × `ys` (rows of the band) as drawn in.
    fn touch(&mut self, xs: std::ops::RangeInclusive<usize>, ys: std::ops::RangeInclusive<usize>) {
        for ty in ys.start() / TILE..=ys.end() / TILE {
            for tx in xs.start() / TILE..=xs.end() / TILE {
                self.stale[ty * self.across + tx] = true;
            }
        }
    }

    /// Is every cell `xs` × `ys` of `depth` (the band's) nearer than `z`?
    /// Whole blocks are judged by their furthest cell, blocks the box only
    /// partly covers cell by cell, so the answer is the cell-by-cell one.
    fn behind(
        &mut self,
        depth: &[f32],
        xs: std::ops::RangeInclusive<usize>,
        ys: std::ops::RangeInclusive<usize>,
        z: f32,
    ) -> bool {
        let (x0, x1, y0, y1) = (*xs.start(), *xs.end(), *ys.start(), *ys.end());
        for ty in y0 / TILE..=y1 / TILE {
            let (r0, r1) = (ty * TILE, ((ty + 1) * TILE).min(self.h) - 1);
            for tx in x0 / TILE..=x1 / TILE {
                let (c0, c1) = (tx * TILE, ((tx + 1) * TILE).min(self.w) - 1);
                let k = ty * self.across + tx;
                if self.stale[k] {
                    let mut far = f32::NEG_INFINITY;
                    for y in r0..=r1 {
                        for d in &depth[y * self.w + c0..=y * self.w + c1] {
                            far = far.max(*d);
                        }
                    }
                    self.far[k] = far;
                    self.stale[k] = false;
                }
                if self.far[k] < z {
                    continue;
                }
                // only part of the block in the box: its own cells decide
                let (a0, a1, b0, b1) = (c0.max(x0), c1.min(x1), r0.max(y0), r1.min(y1));
                if (a0, a1, b0, b1) == (c0, c1, r0, r1) {
                    return false;
                }
                for y in b0..=b1 {
                    if depth[y * self.w + a0..=y * self.w + a1]
                        .iter()
                        .any(|d| d.is_nan() || *d >= z)
                    {
                        return false;
                    }
                }
            }
        }
        true
    }
}

struct DepthBuffer {
    lo: DVec2,
    px: f64,
    w: usize,
    h: usize,
    depth: Vec<f32>,
    /// Shaded colour per cell, rows from the bottom, when shading.
    rgba: Option<Vec<u8>>,
    /// Which element (by its index in the faces) is nearest in each cell.
    nearest: Vec<u32>,
    /// How deep that element goes in each cell (its far side), once
    /// [`DepthBuffer::render_backs`] has run.
    back: Vec<f32>,
    /// The furthest depth in the 3 × 3 cells around each cell (what
    /// [`DepthBuffer::visible`] compares with), once
    /// [`DepthBuffer::prepare_sampling`] has run; nothing for the cells on
    /// the border.
    around: Vec<f32>,
    /// The furthest depth in each 8 × 8 block, rows of blocks from the
    /// bottom: an edge whose cells (and their neighbours) all lie in blocks
    /// nearer than it is hidden all along.
    blocks: Vec<f32>,
    /// The surface material of each element (by its index in the faces),
    /// where it has one that joins flush faces of others into one: see
    /// [`surface_materials`].
    surfaces: Vec<Option<ElementId>>,
}

/// No element in the cell.
const EMPTY: u32 = u32::MAX;

/// How far apart in depth two elements finished in one material may be
/// and still show one surface, m: a render of 10 mm against one of 5.
const SAME_SURFACE: f32 = 0.02;

/// Direction light comes from, in view coordinates (x right, y up, depth away).
const LIGHT: DVec3 = DVec3::new(-0.45, 0.65, -0.62);

impl DepthBuffer {
    fn render(faces: &Faces, lo: DVec2, hi: DVec2, shade: bool) -> Self {
        let size = hi - lo;
        let px = (size.x.max(size.y) / 2048.0).max(0.005);
        let w = (size.x / px).fceil() as usize + 1;
        let h = (size.y / px).fceil() as usize + 1;
        let mut buf = Self {
            lo,
            px,
            w,
            h,
            depth: vec![f32::INFINITY; w * h],
            rgba: shade.then(|| vec![0; w * h * 4]),
            nearest: vec![EMPTY; w * h],
            back: vec![f32::NEG_INFINITY; w * h],
            around: Vec::new(),
            blocks: Vec::new(),
            surfaces: Vec::new(),
        };
        let light = LIGHT.normalize();
        // every triangle in cells, with its shade and its element, in order
        let tris: Vec<([DVec3; 3], [u8; 3], u32)> = faces
            .iter()
            .enumerate()
            .flat_map(|(index, (_, color, tris))| {
                let buf = &buf;
                tris.iter().map(move |t| {
                    let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                    let lit = 0.55 + 0.45 * n.dot(light).abs();
                    let c = color.map(|c| ((c as f64 * lit).clamp(0.0, 1.0) * 255.0) as u8);
                    (t.map(|p| buf.to_px(p)), c, index as u32)
                })
            })
            .collect();
        // each element's triangles, its box in cells and its nearest depth;
        // the nearest elements go first, so what stands wholly behind them
        // can be passed over (the flats behind a tower's front walls)
        let mut spans: Vec<(usize, usize, [f64; 4], f32)> = Vec::with_capacity(faces.len());
        let mut at = 0;
        for (_, _, ts) in faces {
            let mut b = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            let mut z = f64::INFINITY;
            for (t, _, _) in &tris[at..at + ts.len()] {
                for p in t {
                    b = [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)];
                    z = z.min(p.z);
                }
            }
            spans.push((at, at + ts.len(), b, z as f32));
            at += ts.len();
        }
        let mut order: Vec<usize> = (0..spans.len()).collect();
        order.sort_by(|&i, &j| spans[i].3.total_cmp(&spans[j].3));
        // bands of rows on every core; an element's index settles a tie
        // in depth, so every cell ends as a scan in scene order left it
        // narrow bands, several a core, taken in turn: what is drawn is
        // seldom spread evenly down the view (sky over a tower, ground
        // under a house)
        let cores = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .clamp(1, 16);
        let rows = h.div_ceil(cores * 4).max(TILE);
        let (depth, nearest) = (&mut buf.depth, &mut buf.nearest);
        let rgba: Vec<Option<&mut [u8]>> = match &mut buf.rgba {
            Some(r) => r.chunks_mut(rows * w * 4).map(Some).collect(),
            None => (0..h.div_ceil(rows)).map(|_| None).collect(),
        };
        let bands = std::sync::Mutex::new(
            depth
                .chunks_mut(rows * w)
                .zip(nearest.chunks_mut(rows * w))
                .zip(rgba)
                .enumerate(),
        );
        std::thread::scope(|scope| {
            for _ in 0..cores {
                let (tris, spans, order, bands) = (&tris, &spans, &order, &bands);
                scope.spawn(move || loop {
                    let next = bands.lock().unwrap_or_else(|e| e.into_inner()).next();
                    let Some((k, ((dc, nc), mut rc))) = next else {
                        break;
                    };
                    let y0 = k * rows;
                    let y1 = (y0 + rows).min(h);
                    let base = y0 * w;
                    let mut tiles = Tiles::new(w, y1 - y0);
                    for &e in order {
                        let (from, to, b, z) = spans[e];
                        let ylo = (b[1].ffloor() - 1.0).max(y0 as f64) as usize;
                        let yhi = ((b[3].fceil() + 1.0).max(0.0) as usize).min(y1 - 1);
                        if b[1] > b[3] || ylo > yhi || b[3] + 1.0 < y0 as f64 {
                            continue;
                        }
                        let xlo = (b[0].ffloor() - 1.0).max(0.0) as usize;
                        let xhi = ((b[2].fceil() + 1.0).max(0.0) as usize).min(w - 1);
                        // wholly behind what is drawn: every cell of its
                        // box nearer than its nearest point
                        if xlo <= xhi && tiles.behind(dc, xlo..=xhi, ylo - y0..=yhi - y0, z - 1e-3)
                        {
                            continue;
                        }
                        for (t, c, index) in &tris[from..to] {
                            // the cells the triangle can reach, as cover_rows
                            // works them out; skipped when every one of them
                            // is nearer than the triangle's nearest corner
                            // (it could change none of them)
                            let tx0 = t[0].x.min(t[1].x).min(t[2].x).ffloor().max(0.0) as usize;
                            let tx1 = (t[0].x.max(t[1].x).max(t[2].x).fceil() as usize).min(w - 1);
                            let ty0 =
                                (t[0].y.min(t[1].y).min(t[2].y).ffloor().max(0.0) as usize).max(y0);
                            let ty1 = (t[0].y.max(t[1].y).max(t[2].y).fceil() as usize)
                                .min(h - 1)
                                .min(y1 - 1);
                            if tx0 > tx1 || ty0 > ty1 {
                                continue;
                            }
                            let tz = t[0].z.min(t[1].z).min(t[2].z) as f32;
                            if tiles.behind(dc, tx0..=tx1, ty0 - y0..=ty1 - y0, tz - 1e-3) {
                                continue;
                            }
                            let mut drew = false;
                            cover_rows(t, w, h, y0..y1, |i, d| {
                                let j = i - base;
                                if d < dc[j] || (d == dc[j] && *index < nc[j]) {
                                    dc[j] = d;
                                    nc[j] = *index;
                                    drew = true;
                                    if let Some(rc) = rc.as_deref_mut() {
                                        rc[j * 4..j * 4 + 4]
                                            .copy_from_slice(&[c[0], c[1], c[2], 255]);
                                    }
                                }
                            });
                            if drew {
                                tiles.touch(tx0..=tx1, ty0 - y0..=ty1 - y0);
                            }
                        }
                    }
                });
            }
        });
        buf
    }

    /// Find how deep the nearest element goes in each cell: the furthest
    /// of its own faces there.
    fn render_backs(&mut self, faces: &Faces) {
        let tris: Vec<([DVec3; 3], u32)> = faces
            .iter()
            .enumerate()
            .flat_map(|(index, (_, _, tris))| {
                let me = &*self;
                tris.iter()
                    .map(move |t| (t.map(|p| me.to_px(p)), index as u32))
            })
            .collect();
        let (w, h) = (self.w, self.h);
        let rows = band_rows(h);
        let nearest = &self.nearest;
        std::thread::scope(|scope| {
            for (k, bc) in self.back.chunks_mut(rows * w).enumerate() {
                let tris = &tris;
                scope.spawn(move || {
                    let y0 = k * rows;
                    let base = y0 * w;
                    for (t, index) in tris {
                        cover_rows(t, w, h, y0..(y0 + rows).min(h), |i, d| {
                            if nearest[i] == *index && d > bc[i - base] {
                                bc[i - base] = d;
                            }
                        });
                    }
                });
            }
        });
    }

    /// Work out [`DepthBuffer::blocks`], and with `neighbours`
    /// [`DepthBuffer::around`] (so sampling an edge looks up one cell
    /// instead of nine), on every core.
    fn prepare_sampling(&mut self, neighbours: bool) {
        let (w, h) = (self.w, self.h);
        if w < 3 || h < 3 {
            return;
        }
        // in bands of whole blocks, on every core
        let rows = band_rows(h).div_ceil(TILE) * TILE;
        let across = w.div_ceil(TILE);
        let mut blocks = vec![f32::NEG_INFINITY; across * h.div_ceil(TILE)];
        let mut around = if neighbours {
            vec![0.0f32; w * h]
        } else {
            Vec::new()
        };
        let mut pieces: Vec<Option<&mut [f32]>> = if neighbours {
            around.chunks_mut(rows * w).map(Some).collect()
        } else {
            (0..h.div_ceil(rows)).map(|_| None).collect()
        };
        let depth = &self.depth;
        std::thread::scope(|scope| {
            for (k, (bl, piece)) in blocks
                .chunks_mut(rows / TILE * across)
                .zip(pieces.iter_mut())
                .enumerate()
            {
                scope.spawn(move || {
                    let y0 = k * rows;
                    let mut tall = vec![0.0f32; w];
                    for y in y0..(y0 + rows).min(h) {
                        let line = &mut bl[((y - y0) / TILE) * across..][..across];
                        for (t, cells) in depth[y * w..][..w].chunks(TILE).enumerate() {
                            for d in cells {
                                line[t] = line[t].max(*d);
                            }
                        }
                        let Some(piece) = piece.as_deref_mut() else {
                            continue;
                        };
                        // the furthest of the three cells above, at and
                        // below each cell, then of three of those side by
                        // side; nothing to compare on the border
                        let row = &mut piece[(y - y0) * w..][..w];
                        if y == 0 || y == h - 1 {
                            row.fill(f32::INFINITY);
                            continue;
                        }
                        let (a, b, c) = (
                            &depth[(y - 1) * w..][..w],
                            &depth[y * w..][..w],
                            &depth[(y + 1) * w..][..w],
                        );
                        for x in 0..w {
                            tall[x] = a[x].max(b[x]).max(c[x]);
                        }
                        row[0] = f32::INFINITY;
                        row[w - 1] = f32::INFINITY;
                        for x in 1..w - 1 {
                            row[x] = tall[x - 1].max(tall[x]).max(tall[x + 1]);
                        }
                    }
                });
            }
        });
        drop(pieces);
        self.around = around;
        self.blocks = blocks;
    }

    /// Is `a`-`b` hidden all along, without sampling it: every cell its
    /// samples look at (with their neighbours) nearer than its nearest
    /// end by more than [`DepthBuffer::visible`]'s tolerance? Only says
    /// yes when sampling would find no visible point.
    fn hidden_along(&self, a: DVec3, b: DVec3) -> bool {
        if self.blocks.is_empty() {
            return false;
        }
        let (p, q) = (self.to_px(a), self.to_px(b));
        // the cells around each sample's, and one more: a point along the
        // edge may round past its end
        let (x0, y0) = (p.x.min(q.x).ffloor() - 2.0, p.y.min(q.y).ffloor() - 2.0);
        let (x1, y1) = (p.x.max(q.x).ffloor() + 2.0, p.y.max(q.y).ffloor() + 2.0);
        // a sample by the border is always visible
        if !(x0 >= 0.0 && y0 >= 0.0 && x1 <= (self.w - 1) as f64 && y1 <= (self.h - 1) as f64) {
            return false;
        }
        let z = a.z.min(b.z) as f32 - 0.03;
        let across = self.w.div_ceil(TILE);
        let (tx0, tx1) = (x0 as usize / TILE, x1 as usize / TILE);
        (y0 as usize / TILE..=y1 as usize / TILE).all(|ty| {
            self.blocks[ty * across + tx0..=ty * across + tx1]
                .iter()
                .all(|f| *f < z)
        })
    }

    /// Is the point inside another element than `own`: behind the near
    /// face of the element nearest there and in front of its far one?
    fn inside_other(&self, p: DVec3, own: usize) -> bool {
        let q = self.to_px(p);
        let (x, y) = (q.x.ffloor(), q.y.ffloor());
        if x < 0.0 || y < 0.0 || x as usize >= self.w || y as usize >= self.h {
            return false;
        }
        let i = y as usize * self.w + x as usize;
        let by = self.nearest[i];
        let z = p.z as f32;
        by != EMPTY && by != own as u32 && z > self.depth[i] + 0.02 && z < self.back[i] + 0.02
    }

    /// The shaded colours as an image item, if shading.
    fn image(&self) -> Option<PlanItem> {
        let src = self.rgba.as_ref()?;
        // the buffer's rows run from the bottom; images run from the top
        let mut rgba = Vec::with_capacity(src.len());
        for row in src.chunks(self.w * 4).rev() {
            rgba.extend_from_slice(row);
        }
        Some(PlanItem::Image {
            id: ElementId::NIL,
            raster: std::sync::Arc::new(crate::raster::Raster {
                width: self.w,
                height: self.h,
                rgba,
                key: 0,
            }),
            lo: self.lo,
            hi: self.lo + DVec2::new(self.w as f64, self.h as f64) * self.px,
            clip: None,
        })
    }

    fn to_px(&self, p: DVec3) -> DVec3 {
        DVec3::new(
            (p.x - self.lo.x) / self.px,
            (p.y - self.lo.y) / self.px,
            p.z,
        )
    }

    /// Is the point no further than the nearest face around it (with tolerance)?
    /// Is everything in the view box `lo`–`hi` (x and y across the view,
    /// z its depth) behind what is drawn there already? Then nothing of an
    /// element inside it can show: the furniture of a tower's flats behind
    /// its front walls.
    fn hides_box(&self, lo: DVec3, hi: DVec3) -> bool {
        let (a, b) = (self.to_px(lo), self.to_px(hi));
        let (x0, y0) = (a.x.ffloor() as isize - 1, a.y.ffloor() as isize - 1);
        let (x1, y1) = (b.x.fceil() as isize + 1, b.y.fceil() as isize + 1);
        if x0 < 0 || y0 < 0 || x1 as usize >= self.w || y1 as usize >= self.h {
            return false;
        }
        let z = lo.z as f32 - 0.05;
        (y0..=y1).all(|y| {
            let row = &self.depth[y as usize * self.w..][..self.w];
            row[x0 as usize..=x1 as usize].iter().all(|d| *d < z)
        })
    }

    fn visible(&self, p: DVec3) -> bool {
        let q = self.to_px(p);
        let (cx, cy) = (q.x.ffloor() as isize, q.y.ffloor() as isize);
        if !self.around.is_empty() {
            // a neighbour off the buffer: visible
            if cx < 1 || cy < 1 || cx as usize >= self.w - 1 || cy as usize >= self.h - 1 {
                return true;
            }
            return p.z as f32 <= self.around[cy as usize * self.w + cx as usize] + 0.02;
        }
        let mut far = f32::NEG_INFINITY;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (x, y) = (cx + dx, cy + dy);
                if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
                    return true;
                }
                far = far.max(self.depth[y as usize * self.w + x as usize]);
            }
        }
        p.z as f32 <= far + 0.02
    }

    /// Is `p`, on an edge running square to `across` (a unit direction
    /// in the drawing), a seam in a flat face: the same solid nearest on
    /// both sides of it, at one depth, and the edge on that face or just
    /// behind it? Parts butted together (a frame's jambs and its head, a
    /// layer's reveals) leave such seams; they are not drawn.
    fn seam(&self, p: DVec3, across: DVec2) -> bool {
        const FLUSH: f32 = 0.001;
        let side = |k: f64| {
            let q = self.to_px(p + (across * (k * self.px)).extend(0.0));
            let (x, y) = (q.x.ffloor() as isize, q.y.ffloor() as isize);
            if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
                return None;
            }
            let i = y as usize * self.w + x as usize;
            (self.nearest[i] != EMPTY).then_some((self.nearest[i], self.depth[i]))
        };
        match (side(-2.5), side(2.5)) {
            (Some((a, da)), Some((b, db))) if a == b => {
                (da - db).abs() < FLUSH && p.z as f32 > da - FLUSH
            }
            // two elements finished in one material, standing into each
            // other or butted: one surface, even a render's thickness
            // proud of the other (a lintel's 10 mm over the columns' 5)
            (Some((a, da)), Some((b, db))) if self.one_surface(a, b) => {
                (da - db).abs() < SAME_SURFACE && p.z as f32 > da.min(db) - FLUSH
            }
            _ => false,
        }
    }

    /// Do elements `a` and `b` (indices in the faces) show one surface:
    /// the same element, or two finished in the same material?
    fn one_surface(&self, a: u32, b: u32) -> bool {
        a == b
            || matches!(
                (self.surfaces.get(a as usize), self.surfaces.get(b as usize)),
                (Some(Some(x)), Some(Some(y))) if x == y
            )
    }

    /// The stretches of `a`-`b` where `keep` holds, in drawing coordinates
    /// and depth.
    fn runs(&self, a: DVec3, b: DVec3, keep: impl Fn(DVec3) -> bool) -> Vec<(DVec3, DVec3)> {
        let len_px = ((b - a).truncate().length() / self.px).fceil().max(1.0) as usize;
        let steps = len_px * 2;
        let mut runs = Vec::new();
        let mut start: Option<f64> = None;
        let mut last = 0.0;
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            let vis = keep(a + (b - a) * t);
            match (vis, start) {
                (true, None) => start = Some(t),
                (false, Some(s)) => {
                    runs.push((s, last));
                    start = None;
                }
                _ => {}
            }
            if vis {
                last = t;
            }
        }
        if let Some(s) = start {
            runs.push((s, 1.0));
        }
        runs.into_iter()
            .filter(|(s, e)| e > s)
            .map(|(s, e)| (a + (b - a) * s, a + (b - a) * e))
            .collect()
    }
}

/// Is `id` the outline of an existing building?
fn is_existing_building(model: &Model, id: ElementId) -> bool {
    matches!(model.get(id).map(|e| &e.kind),
        Some(ElementKind::Site(s)) if s.is_building())
}

#[cfg(test)]
mod tests {
    /// The depth buffer as one scan of every triangle's whole box (how it
    /// was built before it ran in bands on every core).
    fn scanned(faces: &Faces, lo: DVec2, hi: DVec2) -> DepthBuffer {
        let mut buf = DepthBuffer::render(&Vec::new(), lo, hi, true);
        let (w, h) = (buf.w, buf.h);
        let light = LIGHT.normalize();
        for (index, (_, color, tris)) in faces.iter().enumerate() {
            for t in tris {
                let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                let lit = 0.55 + 0.45 * n.dot(light).abs();
                let c = color.map(|c| ((c as f64 * lit).clamp(0.0, 1.0) * 255.0) as u8);
                let [a, b, cc] = t.map(|p| buf.to_px(p));
                let area = (b - a).truncate().perp_dot((cc - a).truncate());
                if area.abs() < 1e-12 {
                    continue;
                }
                let x0 = a.x.min(b.x).min(cc.x).floor().max(0.0) as usize;
                let x1 = (a.x.max(b.x).max(cc.x).ceil() as usize).min(w - 1);
                let y0 = a.y.min(b.y).min(cc.y).floor().max(0.0) as usize;
                let y1 = (a.y.max(b.y).max(cc.y).ceil() as usize).min(h - 1);
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let p = glam::DVec2::new(x as f64 + 0.5, y as f64 + 0.5);
                        let w0 = (cc - b).truncate().perp_dot(p - b.truncate()) / area;
                        let w1 = (a - cc).truncate().perp_dot(p - cc.truncate()) / area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                            continue;
                        }
                        let d = (w0 * a.z + w1 * b.z + w2 * cc.z) as f32;
                        let i = y * w + x;
                        if d < buf.depth[i] {
                            buf.depth[i] = d;
                            buf.nearest[i] = index as u32;
                            let rgba = buf.rgba.as_mut().unwrap();
                            rgba[i * 4..i * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
                        }
                    }
                }
            }
        }
        buf
    }

    /// The parallel map keeps the order and the indices of what it maps.
    #[test]
    fn par_map_keeps_order() {
        let items: Vec<usize> = (0..1000).collect();
        let out = par_map(&items, |i, t| (i, *t * 2));
        assert!(out
            .iter()
            .enumerate()
            .all(|(k, (i, v))| *i == k && *v == k * 2));
    }

    /// The depth buffer built in bands, row spans only, is the scan's,
    /// cell for cell, for the starter house's sections, elevations and 3D
    /// views.
    #[test]
    fn banded_depth_buffer_is_the_whole_scan() {
        let m = creabim_core::starter::starter_house();
        let scene = crate::scene::drawn_scene(&m);
        let mut checked = 0;
        for e in m.iter() {
            let ElementKind::View(v) = &e.kind else {
                continue;
            };
            let (faces, crop) = match v.kind {
                creabim_core::ViewKind::Section {
                    start, end, depth, ..
                } => {
                    let frame = SectionFrame::new(start, end, depth);
                    let project = |p: DVec3| frame.project(p);
                    (
                        project_faces(&scene, &project, frame.depth),
                        Some((0.0, frame.length)),
                    )
                }
                creabim_core::ViewKind::Axonometric { azimuth, altitude } => {
                    let frame = AxoFrame::new(&m, azimuth, altitude);
                    let project = |p: DVec3| frame.project(p);
                    (project_faces(&scene, &project, frame.radius * 2.0), None)
                }
                _ => continue,
            };
            let (lo, hi) = extents(&faces, crop);
            let fast = DepthBuffer::render(&faces, lo, hi, true);
            let slow = scanned(&faces, lo, hi);
            assert_eq!((fast.w, fast.h), (slow.w, slow.h));
            let same_depth = fast
                .depth
                .iter()
                .zip(&slow.depth)
                .all(|(a, b)| a.to_bits() == b.to_bits());
            assert!(same_depth, "{}: depths differ", e.name);
            assert!(fast.nearest == slow.nearest, "{}: nearest differ", e.name);
            assert!(fast.rgba == slow.rgba, "{}: shading differs", e.name);
            checked += 1;
        }
        assert!(checked >= 8, "only {checked} views checked");
    }

    use super::*;

    #[test]
    fn cut_hatches_lie_on_a_very_light_ground_except_in_renovation() {
        use creabim_core::graphics::HatchGround;
        let m = creabim_core::starter::starter_house();
        let plan = m.iter().find(|e| e.name == "Ground Floor plan").unwrap().id;
        let grounds = |m: &Model| -> Vec<Option<[f32; 3]>> {
            view_drawing(m, plan)
                .unwrap()
                .items
                .iter()
                .filter_map(|i| match i {
                    PlanItem::Fill { hatch, rgb, .. }
                        if !matches!(
                            hatch,
                            creabim_core::Hatch::Solid | creabim_core::Hatch::Empty
                        ) =>
                    {
                        Some(*rgb)
                    }
                    _ => None,
                })
                .collect()
        };
        let base = grounds(&m);
        assert!(!base.is_empty());
        assert!(base.iter().all(|c| *c == Some([0.965; 3])), "{base:?}");
        let with = |f: &dyn Fn(&mut creabim_core::View)| {
            let mut doc = creabim_core::document::Document::from_model(m.clone());
            doc.edit(plan, "g", |e| {
                if let ElementKind::View(v) = &mut e.kind {
                    f(v);
                }
            })
            .unwrap();
            grounds(doc.model())
        };
        let paper = with(&|v| v.graphics.hatch_ground = HatchGround::Paper);
        assert!(paper.iter().all(|c| *c == Some([1.0; 3])));
        let grey = with(&|v| v.graphics.hatch_ground = HatchGround::Grey);
        assert!(grey.iter().all(|c| c.is_none()));
        let reno = with(&|v| v.reno = Some(creabim_core::reno::RenoView::New));
        assert!(reno.iter().all(|c| c.is_none()));
    }

    /// A drafted fill (Výplň) keeps the background chosen for it in every
    /// drawing style: see-through gets no ground under its hatch, its
    /// material's colour stays in Technical, and Clean keeps it.
    #[test]
    fn a_drafted_fill_keeps_its_own_look_in_any_style() {
        use creabim_core::graphics::DrawingStyle as S;
        use creabim_core::{DetailItem, DetailKind, Element, FillBack, FillLook, Transaction};
        let m = creabim_core::starter::starter_house();
        let plan = m.iter().find(|e| e.name == "Ground Floor plan").unwrap().id;
        let ground = m
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Material(x) if !matches!(x.hatch, Hatch::Solid | Hatch::Empty)))
            .map(|e| e.id);
        let mut doc = creabim_core::document::Document::from_model(m);
        let pts = vec![
            DVec2::new(1.0, 1.0),
            DVec2::new(3.0, 1.0),
            DVec2::new(3.0, 2.0),
            DVec2::new(1.0, 2.0),
        ];
        let fill = |back| {
            Element::new(
                "Výplň",
                ElementKind::Detail(DetailItem::new(
                    plan,
                    DetailKind::Fill(FillLook {
                        material: ground,
                        back,
                        ..Default::default()
                    }),
                    pts.clone(),
                )),
            )
        };
        let (clear, colour) = (fill(FillBack::None), fill(FillBack::Colour));
        let (c, k) = (clear.id, colour.id);
        doc.commit(Transaction::new("f").insert(clear).insert(colour))
            .unwrap();
        for style in [
            S::Technical,
            S::ColourHatch,
            S::Poche,
            S::Clean,
            S::GreyWash,
        ] {
            let mut d = creabim_core::document::Document::from_model(doc.model().clone());
            d.edit(plan, "g", |e| {
                if let ElementKind::View(v) = &mut e.kind {
                    v.graphics.drawing_style = style;
                }
            })
            .unwrap();
            let items = view_drawing(d.model(), plan).unwrap().items;
            let of = |id| -> Vec<Option<[f32; 3]>> {
                items
                    .iter()
                    .filter_map(|i| match i {
                        PlanItem::Fill { id: i, rgb, .. } if *i == id => Some(*rgb),
                        _ => None,
                    })
                    .collect()
            };
            assert_eq!(of(c), [None], "{style:?}");
            let own = of(k);
            assert!(
                own.len() == 1 && own[0].is_some_and(|c| c != [0.965; 3]),
                "{style:?} {own:?}"
            );
        }
    }

    /// An elevation's height limits leave out what is below and above
    /// them, the levels between them kept whole (George 2026-12-04).
    #[test]
    fn height_limits_cut_an_elevation_off_below_and_above() {
        let m = creabim_core::starter::starter_house();
        let (elev, _) = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v)
                    if matches!(v.kind, creabim_core::ViewKind::Section { cut: false, .. }) =>
                {
                    Some((e.id, v.clone()))
                }
                _ => None,
            })
            .expect("an elevation");
        let ys = |d: &Drawing| -> Vec<f64> {
            d.items
                .iter()
                .filter_map(|i| match i {
                    PlanItem::Line { a, b, .. } => Some([a.y, b.y]),
                    _ => None,
                })
                .flatten()
                .collect()
        };
        let whole = view_drawing(&m, elev).unwrap();
        let all = ys(&whole);
        let lo = all.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = all.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        assert!(lo < 0.0, "the starter house goes below ±0.000: {lo}");
        let (bottom, top) = (0.0, hi - 1.0);
        let mut doc = creabim_core::document::Document::from_model(m.clone());
        doc.edit(elev, "h", |e| {
            if let ElementKind::View(v) = &mut e.kind {
                v.heights = creabim_core::HeightLimits {
                    bottom: Some(bottom),
                    top: Some(top),
                };
            }
        })
        .unwrap();
        let cut = view_drawing(doc.model(), elev).unwrap();
        let level = |id: &ElementId| {
            matches!(
                doc.model().get(*id).map(|e| &e.kind),
                Some(ElementKind::Level(_))
            )
        };
        for it in &cut.items {
            if let PlanItem::Line { id, a, b, .. } = it {
                if !level(id) {
                    assert!(a.y >= bottom - 1e-9 && b.y >= bottom - 1e-9, "{it:?}");
                    assert!(a.y <= top + 1e-9 && b.y <= top + 1e-9, "{it:?}");
                }
            }
        }
        assert!(cut.items.len() > 10);
        // the limits are saved with the view and read back
        let json = serde_json::to_string(doc.model().get(elev).unwrap()).unwrap();
        assert!(json.contains("heights"));
        let back: creabim_core::Element = serde_json::from_str(&json).unwrap();
        assert_eq!(&back, doc.model().get(elev).unwrap());
    }

    #[test]
    fn an_elevation_shows_sun_shadows_and_colours_only_when_asked() {
        use creabim_core::graphics::DrawingStyle;
        let m = creabim_core::starter::starter_house();
        let elevation = m
            .iter()
            .find(|e| {
                matches!(&e.kind, ElementKind::View(v)
                    if matches!(v.kind, creabim_core::ViewKind::Section { cut: false, .. }))
            })
            .expect("the starter house has elevations")
            .id;
        let shades = |d: &Drawing| -> Vec<[f32; 3]> {
            d.items
                .iter()
                .filter_map(|i| match i {
                    PlanItem::Shade { id, rgb, .. } if *id == ElementId::NIL => Some(*rgb),
                    _ => None,
                })
                .collect()
        };
        // as before: nothing filled
        let base = view_drawing(&m, elevation).unwrap();
        assert!(shades(&base).is_empty());
        let with = |shadows: bool, style: DrawingStyle| {
            let mut doc = creabim_core::document::Document::from_model(m.clone());
            doc.edit(elevation, "look", |e| {
                if let ElementKind::View(v) = &mut e.kind {
                    v.graphics.drawing_style = style;
                    v.look.cues.shadows = shadows.then_some(creabim_core::styles::Shadows {
                        direction: 45.0,
                        length: 2f64.sqrt(),
                        opacity: 0.3,
                    });
                }
            })
            .unwrap();
            view_drawing(doc.model(), elevation).unwrap()
        };
        // shadows: grey on white, the cast ones darker than the own
        let sun = shades(&with(true, DrawingStyle::Technical));
        assert!(!sun.is_empty());
        assert!(sun
            .iter()
            .all(|c| c[0] < 1.0 && c[0] == c[1] && c[1] == c[2]));
        // a colour style fills the surfaces in their colours, without
        // shadows too
        let colours = shades(&with(false, DrawingStyle::MaterialColour));
        assert!(colours.iter().any(|c| c[0] != c[2]));
        // a cut section stays as it was
        let section = m
            .iter()
            .find(|e| {
                matches!(&e.kind, ElementKind::View(v)
                    if matches!(v.kind, creabim_core::ViewKind::Section { cut: true, .. }))
            })
            .unwrap()
            .id;
        let mut doc = creabim_core::document::Document::from_model(m.clone());
        doc.edit(section, "look", |e| {
            if let ElementKind::View(v) = &mut e.kind {
                v.look.cues.shadows = Some(creabim_core::styles::Shadows {
                    direction: 45.0,
                    length: 1.0,
                    opacity: 0.3,
                });
            }
        })
        .unwrap();
        assert!(shades(&view_drawing(doc.model(), section).unwrap()).is_empty());
    }

    #[test]
    fn a_views_drawing_style_changes_its_cut_fills_on_screen_and_paper() {
        use creabim_core::graphics::DrawingStyle;
        let m = creabim_core::starter::starter_house();
        let plan = m.iter().find(|e| e.name == "Ground Floor plan").unwrap().id;
        let fills = |d: &Drawing| {
            d.items
                .iter()
                .filter(|i| matches!(i, PlanItem::Fill { .. }))
                .count()
        };
        let shades = |d: &Drawing| {
            d.items
                .iter()
                .filter(|i| matches!(i, PlanItem::Shade { .. }))
                .count()
        };
        let base = view_drawing(&m, plan).unwrap();
        assert!(fills(&base) > 0);
        for (style, want_fills, more_shades) in [
            (DrawingStyle::Poche, 0, true),
            (DrawingStyle::MaterialColour, 0, true),
            (DrawingStyle::Clean, 0, false),
            (DrawingStyle::ColourWash, 0, true),
            (DrawingStyle::GreyWash, 0, true),
        ] {
            let mut doc = creabim_core::document::Document::from_model(m.clone());
            doc.edit(plan, "style", |e| {
                if let ElementKind::View(v) = &mut e.kind {
                    v.graphics.drawing_style = style;
                }
            })
            .unwrap();
            let d = view_drawing(doc.model(), plan).unwrap();
            assert_eq!(fills(&d), want_fills, "{style:?}");
            assert_eq!(shades(&d) > shades(&base), more_shades, "{style:?}");
        }
    }
    use creabim_core::sample::sample_house;

    fn sample() -> Model {
        sample_house()
    }

    fn section_a(m: &Model) -> ElementId {
        m.iter().find(|e| e.name == "Section A").unwrap().id
    }

    fn set_view(m: &Model, id: ElementId, f: impl FnOnce(&mut creabim_core::View)) -> Model {
        let mut doc = creabim_core::Document::from_model(m.clone());
        doc.edit(id, "Change view", |e| {
            if let ElementKind::View(v) = &mut e.kind {
                f(v);
            }
        })
        .unwrap();
        doc.model().clone()
    }

    #[test]
    fn x_ray_draws_a_beam_buried_in_a_wall_without_changing_the_view() {
        let (m, beam) = creabim_core::sample::sample_with_buried_beam();
        let sec = section_a(&m);
        let dashed = |d: &Drawing| {
            d.items
                .iter()
                .any(|i| matches!(i, PlanItem::Line { id, pen: Pen::Hidden, .. } if *id == beam))
        };
        // the wall's cut covers the beam's
        assert!(!dashed(&view_drawing(&m, sec).unwrap()));
        assert!(dashed(&view_drawing_with(&m, sec, true).unwrap()));
        // the view (and so its sheets) is as it was
        assert!(!dashed(&view_drawing(&m, sec).unwrap()));
    }

    #[test]
    fn a_buried_beam_shows_in_its_material_colour_for_detailing() {
        let (m, beam) = creabim_core::sample::sample_with_buried_beam();
        let sec = section_a(&m);
        let tint = |d: &Drawing| {
            d.items.iter().find_map(|i| match i {
                PlanItem::Tint { id, points, rgb } if *id == beam => Some((points.clone(), *rgb)),
                _ => None,
            })
        };
        assert!(tint(&view_drawing(&m, sec).unwrap()).is_none());
        let coloured = set_view(&m, sec, |v| {
            v.show_hidden = true;
            v.hidden_in_colour = true;
        });
        let d = view_drawing(&coloured, sec).unwrap();
        let (pts, rgb) = tint(&d).expect("the beam is washed in its colour");
        // timber, the beam's material
        assert!(
            (rgb[0] - 0.70).abs() < 0.02 && (rgb[2] - 0.40).abs() < 0.02,
            "{rgb:?}"
        );
        // its section: 0.16 wide about the wall's line, 2.3 to 2.6 high
        let (lo, hi) = pts
            .iter()
            .fold((pts[0], pts[0]), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        assert!(
            (hi.y - 2.6).abs() < 0.02 && (lo.y - 2.3).abs() < 0.02,
            "{lo} {hi}"
        );
        assert!((hi.x - lo.x - 0.16).abs() < 0.02, "{lo} {hi}");
        // drawn over what hides it, under its dashed lines
        let at = |f: &dyn Fn(&PlanItem) -> bool| d.items.iter().position(f).unwrap();
        let tint_at = at(&|i| matches!(i, PlanItem::Tint { id, .. } if *id == beam));
        let dash_at =
            at(&|i| matches!(i, PlanItem::Line { id, pen: Pen::Hidden, .. } if *id == beam));
        let fill_at = at(&|i| matches!(i, PlanItem::Fill { .. }));
        assert!(fill_at < tint_at && tint_at < dash_at);
        // the colour needs hidden elements shown
        let off = set_view(&m, sec, |v| v.hidden_in_colour = true);
        assert!(tint(&view_drawing(&off, sec).unwrap()).is_none());
    }

    #[test]
    fn hulls_are_convex_and_counter_clockwise() {
        let pts = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(1.0, 0.0),
            DVec2::new(0.5, 0.5),
            DVec2::new(1.0, 1.0),
            DVec2::new(0.0, 1.0),
            DVec2::new(1.0, 0.0),
        ];
        let h = convex_hull(pts);
        assert_eq!(h.len(), 4);
        let area: f64 = (0..4).map(|i| h[i].perp_dot(h[(i + 1) % 4])).sum::<f64>() / 2.0;
        assert!((area - 1.0).abs() < 1e-9);
    }

    #[test]
    fn section_through_the_front_door_cuts_walls_and_slabs() {
        let m = sample();
        // line at x = 2.1 running north, looking west
        let d = section_view(
            &m,
            DVec2::new(2.1, -3.0),
            DVec2::new(2.1, 9.0),
            20.0,
            true,
            false,
        );
        let cut_names: std::collections::BTreeSet<String> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Fill { id, .. } => Some(m.get(*id).unwrap().name.clone()),
                _ => None,
            })
            .collect();
        for n in [
            "GF Wall 1",
            "GF Wall 3",
            "FF Wall 1",
            "FF Wall 3",
            "GF Slab",
            "FF Slab",
            "Entrance Canopy",
        ] {
            assert!(cut_names.contains(n), "{n} not cut; got {cut_names:?}");
        }
        assert!(
            !cut_names.contains("GF Partition"),
            "partition at x = 6 is behind the viewer"
        );
        // the front door opening splits GF Wall 1's cut: the slice below the door is
        // missing, so the wall is cut as a lintel above the door only
        let wall1: Vec<_> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Fill { id, points, .. } if m.get(*id).unwrap().name == "GF Wall 1" => {
                    Some(points.clone())
                }
                _ => None,
            })
            .collect();
        assert_eq!(wall1.len(), 1);
        let min_z = wall1[0].iter().map(|p| p.y).fold(f64::MAX, f64::min);
        assert!(
            (min_z - 2.2).abs() < 1e-6,
            "lintel starts at the door head, got {min_z}"
        );
    }

    #[test]
    fn a_guide_on_the_section_plane_shows_there_but_not_in_plans() {
        let mut m = sample();
        let guide = creabim_core::Element::new(
            "Guide",
            ElementKind::Guide(creabim_core::Guide {
                level: None,
                a: DVec3::new(2.1, 0.0, 0.5),
                b: DVec3::new(2.1, 4.0, 2.5),
            }),
        );
        let id = guide.id;
        creabim_core::Transaction::new("t")
            .insert(guide)
            .apply(&mut m)
            .unwrap();
        let d = section_view(
            &m,
            DVec2::new(2.1, -3.0),
            DVec2::new(2.1, 9.0),
            20.0,
            true,
            false,
        );
        assert!(d.items.iter().any(|i| i.id() == id));
        let level = m.levels().next().unwrap().0.id;
        let plan = crate::plan_view(&m, level, 1.2);
        assert!(!plan.items.iter().any(|i| i.id() == id));
    }

    #[test]
    fn an_edge_beside_a_nearer_one_draws_once() {
        let id = ElementId::new();
        // a render's edge and, 5 mm aside and 5 mm deeper, its insulation's
        let lines = vec![
            (id, DVec3::new(0.0, 0.0, 1.0), DVec3::new(0.0, 1.5, 1.0)),
            (
                id,
                DVec3::new(0.005, 0.0, 1.005),
                DVec3::new(0.005, 1.5, 1.005),
            ),
            // a line 5 cm aside is another edge
            (id, DVec3::new(0.05, 0.0, 1.05), DVec3::new(0.05, 1.5, 1.05)),
        ];
        let out = one_line_per_edge(lines);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|(_, a, _)| a.x != 0.005));
        // only where they run together: the deeper one's part past the
        // nearer one's end stays
        let lines = vec![
            (id, DVec3::new(0.0, 0.0, 1.0), DVec3::new(0.0, 1.0, 1.0)),
            (
                id,
                DVec3::new(0.005, 0.0, 1.005),
                DVec3::new(0.005, 1.5, 1.005),
            ),
        ];
        let out = one_line_per_edge(lines);
        let rest: Vec<_> = out.iter().filter(|(_, a, _)| a.x == 0.005).collect();
        assert_eq!(rest.len(), 1);
        assert!((rest[0].1.y - 1.0).abs() < 1e-9 && (rest[0].2.y - 1.5).abs() < 1e-9);
    }

    #[test]
    fn what_an_elevation_passes_through_is_edged_against_the_air() {
        let (g, w) = (ElementId::new(), ElementId::new());
        let square = |x0: f64, x1: f64, y0: f64, y1: f64| {
            vec![
                DVec2::new(x0, y0),
                DVec2::new(x1, y0),
                DVec2::new(x1, y1),
                DVec2::new(x0, y1),
            ]
        };
        // the ground from 0 to 10, a wall standing on it from 4 to 5
        let pieces = vec![
            (g, square(0.0, 10.0, -1.0, 0.0), true, (0.0, 10.0)),
            (w, square(4.0, 5.0, 0.0, 3.0), false, (0.0, 10.0)),
        ];
        let lines: Vec<(DVec2, DVec2)> = air_edges(&pieces)
            .into_iter()
            .map(|it| match it {
                PlanItem::Line {
                    pen: Pen::Cut,
                    a,
                    b,
                    ..
                } => (a, b),
                _ => panic!("a heavy line"),
            })
            .collect();
        let length = |pred: &dyn Fn(&(DVec2, DVec2)) -> bool| -> f64 {
            lines
                .iter()
                .filter(|l| pred(l))
                .map(|(a, b)| a.distance(*b))
                .sum()
        };
        // the ground's top, less where the wall stands on it
        assert!((length(&|(a, b)| a.y == 0.0 && b.y == 0.0) - 9.0).abs() < 1e-9);
        // no underside, no ends of the drawing
        assert_eq!(length(&|(a, b)| a.y == -1.0 && b.y == -1.0), 0.0);
        assert_eq!(length(&|(a, b)| a.x == 0.0 && b.x == 0.0), 0.0);
        // the wall's sides and top
        assert!((length(&|(a, b)| a.y > 0.0 || b.y > 0.0) - 7.0).abs() < 1e-9);
    }

    #[test]
    fn elevation_cuts_nothing_and_hides_the_back_wall() {
        let m = sample();
        // south elevation, standing at y = -4 looking north
        let d = section_view(
            &m,
            DVec2::new(-2.0, -4.0),
            DVec2::new(12.0, -4.0),
            30.0,
            false,
            false,
        );
        assert!(!d.items.iter().any(|i| matches!(i, PlanItem::Fill { .. })));
        let names: std::collections::BTreeSet<String> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Line {
                    id,
                    pen: Pen::Projection,
                    ..
                } => Some(m.get(*id).unwrap().name.clone()),
                _ => None,
            })
            .collect();
        assert!(names.contains("GF Wall 1") && names.contains("Front Door"));
        assert!(names.contains("Entrance Canopy"));
        assert!(
            !names.contains("GF Window 3.1"),
            "a window in the back wall is hidden"
        );
        assert!(
            !names.contains("GF Partition"),
            "the inner partition is hidden"
        );
    }

    #[test]
    fn walls_cut_through_the_slabs_that_sit_in_them() {
        let m = sample();
        let d = section_view(
            &m,
            DVec2::new(2.1, -3.0),
            DVec2::new(2.1, 9.0),
            20.0,
            true,
            false,
        );
        let fills = |kind: &str| -> Vec<Vec<DVec2>> {
            d.items
                .iter()
                .filter_map(|i| match i {
                    PlanItem::Fill { id, points, .. }
                        if m.get(*id).unwrap().name.contains(kind) =>
                    {
                        Some(points.clone())
                    }
                    _ => None,
                })
                .collect()
        };
        let (walls, slabs) = (fills("Wall"), fills("Slab"));
        assert!(!walls.is_empty() && !slabs.is_empty());
        let inside = |p: DVec2, poly: &[DVec2]| {
            let (lo, hi) = poly
                .iter()
                .fold((DVec2::MAX, DVec2::MIN), |(a, b), q| (a.min(*q), b.max(*q)));
            p.cmpgt(lo + 1e-6).all() && p.cmplt(hi - 1e-6).all()
        };
        // no point of a slab's cut lies inside a wall's cut
        for s in &slabs {
            let c = s.iter().copied().sum::<DVec2>() / s.len() as f64;
            for w in &walls {
                assert!(!inside(c, w), "slab piece centred at {c} overlaps a wall");
            }
        }
    }

    #[test]
    fn shaded_views_carry_an_image_under_their_lines() {
        let m = sample();
        let d = axonometric_view(&m, 35.0, 30.0, true);
        let Some(PlanItem::Image { raster, .. }) = d.items.first() else {
            panic!("the image comes first, under the linework");
        };
        assert!(raster.width > 100 && raster.height > 100);
        // some pixels are covered, and the corners are background
        assert!(raster.rgba.chunks(4).any(|p| p[3] == 255));
        assert_eq!(raster.rgba[3], 0);
        assert!(!axonometric_view(&m, 35.0, 30.0, false)
            .items
            .iter()
            .any(|i| matches!(i, PlanItem::Image { .. })));
    }

    #[test]
    fn clipping_keeps_only_the_part_beyond_the_plane() {
        let t = [
            DVec3::new(0.0, 0.0, -1.0),
            DVec3::new(1.0, 0.0, 1.0),
            DVec3::new(0.0, 1.0, 1.0),
        ];
        let parts = clip_triangle(t, 10.0);
        assert!(!parts.is_empty());
        assert!(parts.iter().flatten().all(|p| p.z >= -1e-12));
    }

    #[test]
    fn a_section_on_a_jambs_face_cuts_the_frame_whole() {
        // a frame jamb 0.1 deep beyond the line, its face on the line,
        // its corners there a float's rounding either side of it
        let jitter = |y: f64, z: f64| if (y + z) > 1.0 { 4e-7 } else { -4e-7 };
        let at = |x: f64, y: f64, z: f64| {
            let x = if x == 0.0 { jitter(y, z) } else { x };
            DVec3::new(x, y, z)
        };
        let mut mesh = crate::TriMesh::default();
        let (xs, ys, zs) = ([-0.1, 0.0], [0.0, 0.5], [0.0, 2.0]);
        for (i, x) in xs.iter().enumerate() {
            let n = if i == 0 { -DVec3::X } else { DVec3::X };
            mesh.add_quad(
                [
                    at(*x, ys[0], zs[0]),
                    at(*x, ys[1], zs[0]),
                    at(*x, ys[1], zs[1]),
                    at(*x, ys[0], zs[1]),
                ],
                n,
            );
        }
        for (i, y) in ys.iter().enumerate() {
            let n = if i == 0 { -DVec3::Y } else { DVec3::Y };
            mesh.add_quad(
                [
                    at(xs[0], *y, zs[0]),
                    at(xs[1], *y, zs[0]),
                    at(xs[1], *y, zs[1]),
                    at(xs[0], *y, zs[1]),
                ],
                n,
            );
        }
        for (i, z) in zs.iter().enumerate() {
            let n = if i == 0 { -DVec3::Z } else { DVec3::Z };
            mesh.add_quad(
                [
                    at(xs[0], ys[0], *z),
                    at(xs[1], ys[0], *z),
                    at(xs[1], ys[1], *z),
                    at(xs[0], ys[1], *z),
                ],
                n,
            );
        }
        let item = SceneItem {
            id: ElementId::new(),
            mesh,
            color: [0.5; 3],
            surface: [0.5, 0.0, 1.0],
            ghost: false,
            layer: None,
            finish: None,
        };
        // along +y, looking to -x: the jamb is beyond the line
        let frame = SectionFrame::new(DVec2::new(0.0, -1.0), DVec2::new(0.0, 2.0), 1.0);
        let loops = cut_loops(&item, &frame);
        assert_eq!(loops.len(), 1, "{loops:?}");
        let l = &loops[0];
        let area: f64 = (0..l.len())
            .map(|i| l[i].perp_dot(l[(i + 1) % l.len()]))
            .sum::<f64>()
            / 2.0;
        // the whole face, 0.5 wide and 2 high: no wedge
        assert!((area.abs() - 1.0).abs() < 1e-4, "{area} {l:?}");
    }

    #[test]
    fn a_downpipe_draws_its_outline_not_its_facets() {
        // a round downpipe 100 mm, 3 m upright, seen from the south: its
        // two sides and its ends, no seam between its facets (a line in
        // its axis, George 2026-12-10)
        let ring: Vec<DVec2> = (0..24)
            .map(|i| DVec2::from_angle(std::f64::consts::TAU * i as f64 / 24.0) * 0.05)
            .collect();
        let path = [DVec3::new(0.0, 0.0, 3.0), DVec3::new(0.0, 0.0, 0.0)];
        let item = SceneItem {
            id: ElementId::new(),
            mesh: crate::parts::sweep_mesh_on(&ring, &path, false, DVec3::X),
            color: [0.5; 3],
            surface: [0.5, 0.0, 1.0],
            ghost: false,
            layer: None,
            finish: None,
        };
        let long: Vec<_> = outline_edges_seen(&item, Vec3::Y)
            .into_iter()
            .filter(|(a, b)| (a.z - b.z).abs() > 1.0)
            .collect();
        assert_eq!(long.len(), 2, "{long:?}");
        let xs: Vec<f64> = long.iter().map(|(a, _)| a.x).collect();
        assert!(xs.iter().all(|x| (x.abs() - 0.05).abs() < 1e-3), "{xs:?}");
        assert!(xs[0] * xs[1] < 0.0, "{xs:?}");
        // the facets' seams still draw for anything else
        assert!(
            feature_edges_seen(&item, Vec3::Y).len() > outline_edges_seen(&item, Vec3::Y).len()
        );
    }

    #[test]
    fn a_cut_outline_with_a_gap_is_bridged_not_closed_across() {
        // a thin layer 2 m long, 15 mm thick, its top broken by a 4 cm
        // gap a boolean cut left in its mesh
        let (y0, y1) = (0.0, 0.015);
        let p = |x: f64, y: f64| DVec2::new(x, y);
        let segs = vec![
            (p(0.0, y0), p(2.0, y0)),
            (p(2.0, y0), p(2.0, y1)),
            (p(2.0, y1), p(1.04, y1)),
            (p(1.0, y1), p(0.0, y1)),
            (p(0.0, y1), p(0.0, y0)),
        ];
        let loops = chain(segs);
        assert_eq!(loops.len(), 1, "{loops:?}");
        let l = &loops[0];
        let area: f64 = (0..l.len())
            .map(|i| l[i].perp_dot(l[(i + 1) % l.len()]))
            .sum::<f64>()
            / 2.0;
        // the whole layer, no wedge cut off by a slanted closing line
        assert!((area.abs() - 0.03).abs() < 1e-9, "{area} {l:?}");
        for i in 0..l.len() {
            let d = l[(i + 1) % l.len()] - l[i];
            assert!(d.x.abs() < 1e-9 || d.y.abs() < 1e-9, "slanted {l:?}");
        }
    }

    #[test]
    fn a_solid_of_two_pieces_back_to_back_cuts_as_one_outline() {
        // gravel under two slabs: two blocks standing against each
        // other, their meeting faces left inside the mesh (Rez G)
        let p = |x: f64, y: f64| DVec2::new(x, y);
        let mut mesh = crate::scene::slab_mesh(
            &[p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0)],
            -0.35,
            0.25,
        );
        mesh.append(&crate::scene::slab_mesh(
            &[p(1.0, 0.0), p(2.5, 0.0), p(2.5, 1.0), p(1.0, 1.0)],
            -0.35,
            0.25,
        ));
        let item = SceneItem {
            id: ElementId::new(),
            mesh,
            color: [0.5; 3],
            surface: crate::scene::PLAIN_SURFACE,
            ghost: false,
            layer: None,
            finish: None,
        };
        let frame = SectionFrame::new(p(-1.0, 0.5), p(4.0, 0.5), 2.0);
        let loops = cut_loops(&item, &frame);
        assert_eq!(loops.len(), 1, "{loops:?}");
        // one rectangle 2,5 × 0,25: no line across where the blocks meet
        assert_eq!(loops[0].len(), 4, "{loops:?}");
        let l = &loops[0];
        let area: f64 = (0..l.len())
            .map(|i| l[i].perp_dot(l[(i + 1) % l.len()]))
            .sum::<f64>()
            / 2.0;
        assert!((area.abs() - 2.5 * 0.25).abs() < 1e-6, "{area}");
    }

    #[test]
    fn a_trades_plan_leaves_out_ring_beams_and_the_lintels_over_doors() {
        let m = sample();
        let mut doc = creabim_core::Document::from_model(m.clone());
        // a ring beam on every straight wall of the ground floor
        let plan = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) => match v.kind {
                    creabim_core::ViewKind::Plan { level, .. } => Some((e.id, level)),
                    _ => None,
                },
                _ => None,
            })
            .expect("a plan");
        let mut tx = creabim_core::Transaction::new("Ring beams");
        for e in m.iter() {
            if let ElementKind::Wall(w) = &e.kind {
                if w.level == plan.1 {
                    if let Some(b) = creabim_core::masonry::ring_beam(&m, e.id) {
                        tx = tx.insert(b);
                    }
                }
            }
        }
        doc.commit(tx).unwrap();
        let m = doc.model().clone();
        let left_out = |m: &Model| {
            view_drawing(m, plan.0)
                .unwrap()
                .items
                .iter()
                .filter(|it| trade_plan_leaves_out(m, it))
                .count()
        };
        // the architect's plan draws them, above the cut
        assert!(left_out(&m) > 0);
        let zti = set_view(&m, plan.0, |v| {
            v.trade = Some(creabim_core::viewmodes::Trade::Plumbing)
        });
        assert_eq!(left_out(&zti), 0);
    }
}
