//! Drawings on paper. A [`Canvas`] takes linework in millimetres with y up;
//! SVG, PDF and the app's sheet view all implement it, so a sheet looks the
//! same on screen as in its exports.

use crate::annotate::{dimension_geometry, tag_geometry};
use crate::annotation::{Ends, Marks, TextLook};
use crate::font::TextSetup;
use crate::looks::Looks;
use crate::plan::{Hatch, Pen, PlanItem, PlanView};
use crate::raster::Raster;
use creabim_core::{Font, LineWeights};
use glam::DVec2;
use std::fmt::Write;
use std::sync::Arc;

/// Line style on paper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub width: f64,
    /// 0 is black, 1 is white.
    pub gray: f64,
    /// Dash and gap lengths in mm, for dashed lines.
    pub dash: Option<[f64; 2]>,
}

impl Stroke {
    pub const fn solid(width: f64, gray: f64) -> Self {
        Self {
            width,
            gray,
            dash: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

/// Something that draws in paper millimetres, y up.
pub trait Canvas {
    /// What is drawn from here on belongs to element `id` (none: to the
    /// sheet itself). Only canvases that note who drew what heed it.
    fn of_element(&mut self, _id: Option<creabim_core::ElementId>) {}
    /// An open polyline.
    fn line(&mut self, pts: &[DVec2], stroke: Stroke);
    /// A filled polygon with no outline.
    fn fill(&mut self, pts: &[DVec2], gray: f64);
    /// Text centred vertically on `at`, turned `angle` radians counter-clockwise.
    fn text_angle(&mut self, at: DVec2, size: f64, text: &str, anchor: Anchor, angle: f64);
    /// An image spanning `lo`..`hi`, shown only inside `clip`.
    fn image(&mut self, lo: DVec2, hi: DVec2, clip: Option<(DVec2, DVec2)>, raster: &Arc<Raster>);

    /// An open polyline in a colour (sRGB, 0..1). Canvases without colour
    /// draw it as `line` would.
    fn line_rgb(&mut self, pts: &[DVec2], stroke: Stroke, _rgb: [f32; 3]) {
        self.line(pts, stroke);
    }

    /// A filled polygon in a colour (sRGB, 0..1); black without colour.
    fn fill_rgb(&mut self, pts: &[DVec2], _rgb: [f32; 3]) {
        self.fill(pts, 0.0);
    }

    /// A see-through wash of a colour over what is already drawn, at
    /// [`TINT_ALPHA`]. Canvases without transparency fill it with the
    /// colour mixed toward white instead.
    fn tint(&mut self, pts: &[DVec2], rgb: [f32; 3]) {
        self.fill_rgb(pts, rgb.map(|c| 1.0 - (1.0 - c) * TINT_ALPHA));
    }

    /// Text in a typeface, weight and colour. Canvases that only have one
    /// font draw it as `text_angle` would, at the look's size.
    fn styled_text(&mut self, at: DVec2, text: &str, anchor: Anchor, angle: f64, look: &TextLook) {
        self.text_angle(at, look.size, text, anchor, angle);
    }

    /// Horizontal text centred vertically on `at`.
    fn text(&mut self, at: DVec2, size: f64, text: &str, anchor: Anchor) {
        self.text_angle(at, size, text, anchor, 0.0);
    }

    fn polygon(&mut self, pts: &[DVec2], stroke: Stroke) {
        if let Some(first) = pts.first() {
            let mut closed = pts.to_vec();
            closed.push(*first);
            self.line(&closed, stroke);
        }
    }

    fn rect(&mut self, lo: DVec2, hi: DVec2, stroke: Stroke) {
        self.polygon(
            &[lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)],
            stroke,
        );
    }

    fn circle(&mut self, c: DVec2, r: f64, stroke: Stroke) {
        let pts: Vec<DVec2> = (0..32)
            .map(|i| c + DVec2::from_angle(i as f64 / 32.0 * std::f64::consts::TAU) * r)
            .collect();
        self.polygon(&pts, stroke);
    }
}

/// The grey a colour prints as without colour: its lightness, 0 black.
pub fn luma([r, g, b]: [f32; 3]) -> f64 {
    (0.299 * r + 0.587 * g + 0.114 * b) as f64
}

/// Lines and text in shades of grey stay this dark at least, so that a
/// pale colour (yellow) still shows.
const PALEST_INK: f64 = 0.6;

/// A [`Canvas`] that inks what is drawn on it as `ink` says: in its
/// colours, in shades of grey, or black and white (lines and text black,
/// fills grey by their lightness).
pub struct Inked<'a> {
    pub inner: &'a mut dyn Canvas,
    pub ink: creabim_core::Ink,
}

impl Inked<'_> {
    fn grey_line(&self, g: f64) -> f64 {
        match self.ink {
            creabim_core::Ink::Black => 0.0,
            _ => g.min(PALEST_INK),
        }
    }
}

impl Canvas for Inked<'_> {
    fn of_element(&mut self, id: Option<creabim_core::ElementId>) {
        self.inner.of_element(id);
    }

    fn line(&mut self, pts: &[DVec2], s: Stroke) {
        let s = match self.ink {
            creabim_core::Ink::Black => Stroke { gray: 0.0, ..s },
            _ => s,
        };
        self.inner.line(pts, s);
    }

    fn line_rgb(&mut self, pts: &[DVec2], s: Stroke, rgb: [f32; 3]) {
        match self.ink {
            creabim_core::Ink::Colour => self.inner.line_rgb(pts, s, rgb),
            _ => {
                let gray = self.grey_line(luma(rgb));
                self.inner.line(pts, Stroke { gray, ..s });
            }
        }
    }

    fn fill(&mut self, pts: &[DVec2], gray: f64) {
        self.inner.fill(pts, gray);
    }

    fn fill_rgb(&mut self, pts: &[DVec2], rgb: [f32; 3]) {
        match self.ink {
            creabim_core::Ink::Colour => self.inner.fill_rgb(pts, rgb),
            _ => self.inner.fill(pts, luma(rgb)),
        }
    }

    fn tint(&mut self, pts: &[DVec2], rgb: [f32; 3]) {
        let rgb = match self.ink {
            creabim_core::Ink::Colour => rgb,
            _ => [luma(rgb) as f32; 3],
        };
        self.inner.tint(pts, rgb);
    }

    fn text_angle(&mut self, at: DVec2, size: f64, text: &str, anchor: Anchor, angle: f64) {
        self.inner.text_angle(at, size, text, anchor, angle);
    }

    fn styled_text(&mut self, at: DVec2, text: &str, anchor: Anchor, angle: f64, look: &TextLook) {
        let mut look = *look;
        look.rgb = match (self.ink, look.rgb) {
            (creabim_core::Ink::Colour, rgb) => rgb,
            (creabim_core::Ink::Black, _) | (_, None) => None,
            (_, Some(rgb)) => Some([self.grey_line(luma(rgb)) as f32; 3]),
        };
        self.inner.styled_text(at, text, anchor, angle, &look);
    }

    fn image(&mut self, lo: DVec2, hi: DVec2, clip: Option<(DVec2, DVec2)>, raster: &Arc<Raster>) {
        if self.ink.is_colour() {
            self.inner.image(lo, hi, clip, raster);
            return;
        }
        let mut rgba = raster.rgba.clone();
        for px in rgba.chunks_mut(4) {
            let l = (luma([px[0], px[1], px[2]].map(|c| c as f32 / 255.0)) * 255.0).round() as u8;
            px[..3].fill(l);
        }
        let grey = Arc::new(Raster {
            width: raster.width,
            height: raster.height,
            rgba,
            key: raster.key ^ 0x9e37_79b9,
        });
        self.inner.image(lo, hi, clip, &grey);
    }
}

/// Maps drawing coordinates (model metres) to paper millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaperMap {
    /// Drawing point that lands on `paper`.
    pub model: DVec2,
    pub paper: DVec2,
    /// Scale denominator: 100 means 1:100.
    pub scale: f64,
}

impl PaperMap {
    /// The same drawing placed `by` paper mm further on.
    pub fn moved(&self, by: DVec2) -> Self {
        Self {
            paper: self.paper + by,
            ..*self
        }
    }

    /// Millimetres on paper per metre in the model.
    pub fn k(&self) -> f64 {
        1000.0 / self.scale
    }

    pub fn to_paper(&self, p: DVec2) -> DVec2 {
        self.paper + (p - self.model) * self.k()
    }

    pub fn to_model(&self, p: DVec2) -> DVec2 {
        self.model + (p - self.paper) / self.k()
    }
}

pub const CUT: Stroke = Stroke::solid(0.5, 0.0);
pub const PROJECTION: Stroke = Stroke::solid(0.25, 0.2);
pub const SYMBOL: Stroke = Stroke::solid(0.18, 0.0);
pub const GRID: Stroke = Stroke {
    width: 0.13,
    gray: 0.5,
    dash: Some([4.0, 1.0]),
};
/// The dashes of [`Pen::Overhead`], paper mm: a dash and two dots.
pub const OVERHEAD_DASHES: [f64; 6] = [4.0, 1.0, 0.0, 1.0, 0.0, 1.0];
/// The dashes of [`Pen::StairAbove`], paper mm: a dash and a dot, or a
/// dash and two dots for its hidden edges (the drafted line types').
pub fn stair_above_dashes(hidden: bool) -> &'static [f64] {
    let t = if hidden {
        creabim_core::LineType::DashDotDot
    } else {
        creabim_core::LineType::DashDot
    };
    t.dashes().unwrap_or(&[])
}
/// Lines above the cut plane.
pub const HIDDEN: Stroke = Stroke {
    width: 0.13,
    gray: 0.25,
    dash: Some([2.0, 1.0]),
};
const HATCH: Stroke = Stroke::solid(0.09, 0.2);
/// Dimension and leader lines.
pub const DIMENSION: Stroke = Stroke::solid(0.13, 0.0);
pub const TICK: Stroke = Stroke::solid(0.35, 0.0);
/// Hatch line spacing on paper, mm.
pub const HATCH_SPACING: f64 = 1.2;

/// A pen's stroke at 1:100.
pub fn pen_stroke(pen: Pen) -> Stroke {
    pen_stroke_with(pen, &LineWeights::for_scale(100.0))
}

/// A pen's stroke with a view's line weights: cut heavy, projection
/// medium, symbols, furniture and hatching light, hidden lines light and
/// dashed.
pub fn pen_stroke_with(pen: Pen, w: &LineWeights) -> Stroke {
    match pen {
        Pen::Cut => Stroke {
            width: w.cut,
            ..CUT
        },
        Pen::Projection => Stroke {
            width: w.projection,
            ..PROJECTION
        },
        Pen::Symbol => Stroke {
            width: w.symbol,
            ..SYMBOL
        },
        Pen::Fine => Stroke::solid(w.fine, 0.15),
        Pen::Grid | Pen::Guide => GRID,
        Pen::Hidden => Stroke {
            width: w.hidden,
            ..HIDDEN
        },
        Pen::Overhead => Stroke::solid(w.hidden, 0.0),
        // its dashes come from [`stair_above_dashes`]
        Pen::StairAbove { .. } => Stroke::solid(w.projection, 0.0),
        Pen::HiddenCut => Stroke {
            width: w.cut,
            gray: 0.0,
            dash: Some([3.0, 1.5]),
        },
        Pen::Underlay | Pen::Working => Stroke {
            width: w.hatch,
            ..HATCH
        },
        Pen::Drafted(l) => Stroke {
            width: l.pen.mm(),
            gray: 0.0,
            dash: match l.kind.dashes() {
                Some([d, g]) => Some([*d, *g]),
                _ => None,
            },
        },
    }
}

/// Fill shade for a cut hatch: solid cuts are darker, hatched ones light.
pub fn hatch_fill(h: Hatch) -> f64 {
    match h {
        Hatch::Empty => 1.0,
        Hatch::Solid => 0.6,
        _ => 0.88,
    }
}

/// How strongly a [`PlanItem::Tint`] shows over what it lies on.
pub const TINT_ALPHA: f32 = 0.55;

/// Draw a generated drawing onto a canvas, with the line weights of its
/// scale.
pub fn draw(canvas: &mut dyn Canvas, drawing: &PlanView, map: &PaperMap) {
    draw_with(canvas, drawing, map, &LineWeights::for_scale(map.scale));
}

/// [`draw`] with a view's own line weights.
pub fn draw_with(canvas: &mut dyn Canvas, drawing: &PlanView, map: &PaperMap, w: &LineWeights) {
    draw_looks(canvas, drawing, map, &crate::looks::Looks::plain(*w));
}

/// [`draw`] with a view's looks: its pens, and its style pack's object
/// styles, patterns and overrides.
pub fn draw_looks(canvas: &mut dyn Canvas, drawing: &PlanView, map: &PaperMap, looks: &Looks) {
    let to = |p: DVec2| map.to_paper(p);
    if looks.has_surfaces() {
        let drawn = drawing.items.iter().map(|it| it.id()).collect();
        looks.surfaces(canvas, &drawn, map);
    }
    for it in looks.order(&drawing.items) {
        canvas.of_element(Some(it.id()));
        match it {
            // guides and underlays are for working, not for print
            PlanItem::Line {
                pen: Pen::Guide | Pen::Underlay | Pen::Working,
                ..
            }
            | PlanItem::Arc {
                pen: Pen::Underlay | Pen::Working,
                ..
            } => {}
            PlanItem::Fill {
                id,
                points,
                hatch,
                rgb,
            } => looks.fill(canvas, *id, points, *hatch, *rgb, map),
            PlanItem::Tint { points, rgb, .. }
            | PlanItem::Room {
                points,
                rgb: Some(rgb),
                ..
            } => {
                let pts: Vec<DVec2> = points.iter().map(|p| to(*p)).collect();
                canvas.tint(&pts, *rgb);
            }
            PlanItem::Room { rgb: None, .. } => {}
            PlanItem::Shade { id, points, rgb } => looks.shade(canvas, *id, points, *rgb, map),
            PlanItem::Polygon { id, pen, points } => {
                if *pen == Pen::Cut {
                    looks.fill(canvas, *id, points, Hatch::Solid, None, map);
                }
                let mut pts: Vec<DVec2> = points.iter().map(|p| to(*p)).collect();
                if let Some(first) = pts.first() {
                    pts.push(*first);
                }
                looks.line(canvas, *id, *pen, &pts);
            }
            PlanItem::Line { id, pen, a, b } => looks.line(canvas, *id, *pen, &[to(*a), to(*b)]),
            PlanItem::Arc {
                id,
                pen,
                center,
                radius,
                start,
                end,
            } => {
                let n = crate::detail::arc_steps(end - start);
                let pts: Vec<DVec2> = (0..=n)
                    .map(|i| {
                        let t = start + (end - start) * i as f64 / n as f64;
                        to(*center + DVec2::from_angle(t) * *radius)
                    })
                    .collect();
                looks.line(canvas, *id, *pen, &pts);
            }
            PlanItem::Label { at, text, .. } => {
                let p = to(*at);
                // short tags (grids, section marks) sit in a bubble
                if crate::plan::is_bubble(text) {
                    let r = 2.5 * crate::plan::bubble_scale(text);
                    canvas.circle(p, r, Stroke::solid(0.18, 0.0));
                }
                canvas.text(p, 2.5, text, Anchor::Middle);
            }
            PlanItem::Text {
                at,
                text,
                size,
                align,
                rgb,
                bold,
                ..
            } => {
                if rgb.is_some() || *bold {
                    let look = TextLook {
                        size: *size,
                        rgb: *rgb,
                        bold: *bold,
                        ..TextLook::default()
                    };
                    canvas.styled_text(to(*at), text, *align, 0.0, &look);
                } else {
                    canvas.text(to(*at), *size, text, *align)
                }
            }
            PlanItem::Dimension {
                a,
                b,
                offset,
                text,
                look,
                witness,
                breaks,
                below,
                place,
                ..
            } => {
                let mm = 1.0 / map.k();
                let mut g =
                    dimension_geometry(*a, *b, *offset, *witness, look, mm).placed(place, mm);
                g.break_line(breaks);
                for (p, q) in &g.lines {
                    ink_line(canvas, &[to(*p), to(*q)], DIMENSION, look);
                }
                draw_ends(canvas, &g.ends, look, &to);
                if g.back {
                    let texts = [(g.text_at, Some(text)), (g.below_at, below.as_ref())];
                    for (at, t) in texts {
                        if let Some(t) = t {
                            let pts: Vec<DVec2> =
                                g.patch(at, t, look, mm).iter().map(|p| to(*p)).collect();
                            canvas.fill(&pts, 1.0);
                        }
                    }
                }
                canvas.styled_text(to(g.text_at), text, Anchor::Middle, g.angle, look);
                if let Some(t) = below {
                    canvas.styled_text(to(g.below_at), t, Anchor::Middle, g.angle, look);
                }
            }
            PlanItem::Tag {
                anchor,
                at,
                elbow,
                text,
                round,
                look,
                ..
            } => {
                let g = tag_geometry(*anchor, *at, *elbow, text, *round, look, 1.0 / map.k());
                let mut pts: Vec<DVec2> = g.outline.iter().map(|p| to(*p)).collect();
                if g.closed {
                    canvas.fill(&pts, 1.0);
                    pts.push(pts[0]);
                }
                if pts.len() > 1 {
                    ink_line(canvas, &pts, SYMBOL, look);
                }
                if !g.leader.is_empty() {
                    let pts: Vec<DVec2> = g.leader.iter().map(|p| to(*p)).collect();
                    ink_line(canvas, &pts, DIMENSION, look);
                    draw_ends(canvas, &g.ends, look, &to);
                }
                if let Some(b) = &g.patch {
                    let b: Vec<DVec2> = b.iter().map(|p| to(*p)).collect();
                    canvas.fill(&b, 1.0);
                }
                if let Some((p, q)) = g.divider {
                    ink_line(canvas, &[to(p), to(q)], SYMBOL, look);
                }
                for (p, t) in &g.texts {
                    canvas.styled_text(to(*p), t, Anchor::Middle, 0.0, look);
                }
                let _ = text;
            }
            PlanItem::Annotation { item, .. } => {
                let mm = 1.0 / map.k();
                let marks = item.marks(mm);
                draw_marks(
                    canvas,
                    &marks,
                    &item.look,
                    &to,
                    &item.back_patches(&marks, mm),
                );
            }
            PlanItem::Curve {
                points,
                rgb,
                dashed,
                width,
                ..
            } => {
                let pts: Vec<DVec2> = points.iter().map(|p| to(*p)).collect();
                let stroke = Stroke {
                    width: if *width > 0.0 {
                        *width
                    } else {
                        crate::plan::CURVE_WIDTH
                    },
                    gray: 0.0,
                    dash: dashed.then_some([2.0, 1.2]),
                };
                canvas.line_rgb(&pts, stroke, *rgb);
            }
            PlanItem::Image {
                raster,
                lo,
                hi,
                clip,
                ..
            } => canvas.image(to(*lo), to(*hi), clip.map(|(a, b)| (to(a), to(b))), raster),
        }
    }
    canvas.of_element(None);
}

/// A line in an annotation's colour, or black without one.
fn ink_line(canvas: &mut dyn Canvas, pts: &[DVec2], stroke: Stroke, look: &TextLook) {
    match look.rgb {
        Some(rgb) => canvas.line_rgb(pts, stroke, rgb),
        None => canvas.line(pts, stroke),
    }
}

/// Draw an annotation's linework; `to` takes drawing units to paper mm.
pub fn draw_marks(
    canvas: &mut dyn Canvas,
    marks: &Marks,
    look: &TextLook,
    to: &dyn Fn(DVec2) -> DVec2,
    patches: &[[DVec2; 4]],
) {
    for l in &marks.lines {
        let pts: Vec<DVec2> = l.iter().map(|p| to(*p)).collect();
        ink_line(canvas, &pts, DIMENSION, look);
    }
    for a in &marks.arrows {
        let pts: Vec<DVec2> = a.iter().map(|p| to(*p)).collect();
        canvas.fill_rgb(&pts, look.rgb.unwrap_or([0.0; 3]));
    }
    draw_ends(canvas, &marks.ends, look, to);
    for p in patches {
        let pts: Vec<DVec2> = p.iter().map(|q| to(*q)).collect();
        canvas.fill(&pts, 1.0);
    }
    for t in &marks.texts {
        canvas.styled_text(to(t.at), &t.text, t.anchor, t.angle, look);
    }
}

/// Draw the ends of dimension lines and leaders: thin and heavy strokes
/// and filled shapes, in the annotation's colour.
pub fn draw_ends(
    canvas: &mut dyn Canvas,
    ends: &Ends,
    look: &TextLook,
    to: &dyn Fn(DVec2) -> DVec2,
) {
    let map = |l: &Vec<DVec2>| -> Vec<DVec2> { l.iter().map(|p| to(*p)).collect() };
    for l in &ends.thin {
        ink_line(canvas, &map(l), DIMENSION, look);
    }
    for l in &ends.heavy {
        ink_line(canvas, &map(l), TICK, look);
    }
    for f in &ends.fills {
        canvas.fill_rgb(&map(f), look.rgb.unwrap_or([0.0; 3]));
    }
}

/// An sRGB colour, 0..1, as `#rrggbb`.
pub fn hex(rgb: [f32; 3]) -> String {
    let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", c(rgb[0]), c(rgb[1]), c(rgb[2]))
}

/// Rough width of Helvetica text, mm.
pub fn text_width(text: &str, size: f64) -> f64 {
    let setup = crate::font::setup();
    match &setup.font {
        Some(f) => f.width(text, setup.em(size, creabim_core::Font::Sans)) * setup.stretch,
        None => rough_width(text, size) * setup.stretch,
    }
}

/// Width of `text` in a face like Helvetica, its capitals `size` high,
/// by its kinds of letter.
pub fn rough_width(text: &str, size: f64) -> f64 {
    text.chars()
        .map(|c| match c {
            'i' | 'j' | 'l' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' => 0.25,
            ' ' | 'f' | 't' | 'r' | 'I' | '(' | ')' | '-' => 0.33,
            'm' | 'w' | 'M' | 'W' => 0.85,
            c if c.is_uppercase() || c.is_ascii_digit() => 0.63,
            _ => 0.54,
        })
        .sum::<f64>()
        * size
        / crate::font::SANS_CAP
}

// ---- SVG -----------------------------------------------------------------

/// An SVG page; `finish` returns the document.
pub struct SvgCanvas {
    size: DVec2,
    body: String,
    clips: usize,
    /// The drawings' face and letter width, and whether the face was used.
    setup: TextSetup,
    faced: bool,
}

impl SvgCanvas {
    pub fn new(size: DVec2) -> Self {
        Self::with_setup(size, crate::font::setup())
    }

    /// A page whose text is set as `setup` says.
    pub fn with_setup(size: DVec2, setup: TextSetup) -> Self {
        Self {
            size,
            body: String::new(),
            clips: 0,
            setup,
            faced: false,
        }
    }

    fn y(&self, p: DVec2) -> DVec2 {
        DVec2::new(p.x, self.size.y - p.y)
    }

    pub fn finish(self) -> String {
        // the face travels in the file, so it reads the same anywhere
        let face = match (&self.setup.font, self.faced) {
            (Some(f), true) => format!(
                "<style>@font-face {{ font-family: '{}'; src: url(data:font/{};base64,{}); }}</style>\n",
                f.family.replace(['\'', '<', '&'], ""),
                if f.truetype { "ttf" } else { "otf" },
                crate::raster::base64(&f.bytes)
            ),
            _ => String::new(),
        };
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.1}mm\" height=\"{h:.1}mm\" viewBox=\"0 0 {w:.3} {h:.3}\">\n\
             {face}<rect width=\"100%\" height=\"100%\" fill=\"white\"/>\n{}</svg>\n",
            self.body,
            w = self.size.x,
            h = self.size.y
        )
    }
}

fn svg_gray(g: f64) -> String {
    let v = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{v:02x}{v:02x}{v:02x}")
}

fn points(pts: &[DVec2]) -> String {
    pts.iter()
        .map(|p| format!("{:.3},{:.3}", p.x, p.y))
        .collect::<Vec<_>>()
        .join(" ")
}

impl SvgCanvas {
    fn polyline(&mut self, pts: &[DVec2], s: Stroke, color: &str) {
        let pts: Vec<DVec2> = pts.iter().map(|p| self.y(*p)).collect();
        let dash = s
            .dash
            .map(|[a, b]| format!(" stroke-dasharray=\"{a} {b}\""))
            .unwrap_or_default();
        let _ = writeln!(
            self.body,
            "<polyline points=\"{}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{}\"{dash}/>",
            points(&pts),
            s.width
        );
    }

    fn polygon_fill(&mut self, pts: &[DVec2], color: &str) {
        let pts: Vec<DVec2> = pts.iter().map(|p| self.y(*p)).collect();
        let _ = writeln!(
            self.body,
            "<polygon points=\"{}\" fill=\"{color}\" stroke=\"none\"/>",
            points(&pts),
        );
    }

    fn svg_text(&mut self, at: DVec2, text: &str, anchor: Anchor, angle: f64, look: &TextLook) {
        let size = self.setup.em(look.size, look.font);
        let family = match (look.font, self.setup.face(look.font)) {
            (_, Some(f)) => {
                self.faced = true;
                format!(
                    "'{}', 'Arial Narrow', Helvetica, Arial, sans-serif",
                    f.family.replace(['\'', '<', '&', '"'], "")
                )
            }
            (Font::Sans, _) => "Helvetica, Arial, sans-serif".into(),
            (Font::Serif, _) => "Times, 'Times New Roman', serif".into(),
            (Font::Mono, _) => "Courier, 'Courier New', monospace".into(),
        };
        let mut extra = String::new();
        if look.bold {
            extra.push_str(" font-weight=\"bold\"");
        }
        if look.italic {
            extra.push_str(" font-style=\"italic\"");
        }
        if let Some(rgb) = look.rgb {
            let _ = write!(extra, " fill=\"{}\"", hex(rgb));
        }
        let p = self.y(at);
        let anchor = match anchor {
            Anchor::Start => "start",
            Anchor::Middle => "middle",
            Anchor::End => "end",
        };
        let stretch = self.setup.stretch * look.stretch;
        if (stretch - 1.0).abs() > 1e-9 {
            // narrower or wider letters: squeezed along the text, about its
            // anchor
            let _ = writeln!(
                self.body,
                "<text transform=\"translate({:.3} {:.3}) rotate({:.3}) scale({stretch} 1)\" font-family=\"{family}\" font-size=\"{size}\"{extra} text-anchor=\"{anchor}\" dominant-baseline=\"middle\">{}</text>",
                p.x,
                p.y,
                -angle.to_degrees(),
                xml_escape(text)
            );
            return;
        }
        let rotate = if angle.abs() > 1e-9 {
            format!(
                " transform=\"rotate({:.3} {:.3} {:.3})\"",
                -angle.to_degrees(),
                p.x,
                p.y
            )
        } else {
            String::new()
        };
        let _ = writeln!(
            self.body,
            "<text x=\"{:.3}\" y=\"{:.3}\"{rotate} font-family=\"{family}\" font-size=\"{size}\"{extra} text-anchor=\"{anchor}\" dominant-baseline=\"middle\">{}</text>",
            p.x,
            p.y,
            xml_escape(text)
        );
    }
}

impl Canvas for SvgCanvas {
    fn line(&mut self, pts: &[DVec2], s: Stroke) {
        self.polyline(pts, s, &svg_gray(s.gray));
    }

    fn line_rgb(&mut self, pts: &[DVec2], s: Stroke, rgb: [f32; 3]) {
        self.polyline(pts, s, &hex(rgb));
    }

    fn fill(&mut self, pts: &[DVec2], gray: f64) {
        self.polygon_fill(pts, &svg_gray(gray));
    }

    fn fill_rgb(&mut self, pts: &[DVec2], rgb: [f32; 3]) {
        self.polygon_fill(pts, &hex(rgb));
    }

    fn tint(&mut self, pts: &[DVec2], rgb: [f32; 3]) {
        let pts: Vec<DVec2> = pts.iter().map(|p| self.y(*p)).collect();
        let _ = writeln!(
            self.body,
            "<polygon points=\"{}\" fill=\"{}\" fill-opacity=\"{TINT_ALPHA}\" stroke=\"none\"/>",
            points(&pts),
            hex(rgb),
        );
    }

    fn text_angle(&mut self, at: DVec2, size: f64, text: &str, anchor: Anchor, angle: f64) {
        let look = TextLook {
            size,
            ..TextLook::default()
        };
        self.svg_text(at, text, anchor, angle, &look);
    }

    fn styled_text(&mut self, at: DVec2, text: &str, anchor: Anchor, angle: f64, look: &TextLook) {
        self.svg_text(at, text, anchor, angle, look);
    }

    fn image(&mut self, lo: DVec2, hi: DVec2, clip: Option<(DVec2, DVec2)>, raster: &Arc<Raster>) {
        let clip_attr = match clip {
            Some((a, b)) => {
                self.clips += 1;
                let (ta, tb) = (self.y(DVec2::new(a.x, b.y)), b - a);
                let _ = writeln!(
                    self.body,
                    "<clipPath id=\"c{}\"><rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\"/></clipPath>",
                    self.clips, ta.x, ta.y, tb.x, tb.y
                );
                format!(" clip-path=\"url(#c{})\"", self.clips)
            }
            None => String::new(),
        };
        let top_left = self.y(DVec2::new(lo.x, hi.y));
        let size = hi - lo;
        let _ = writeln!(
            self.body,
            "<image x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" preserveAspectRatio=\"none\"{clip_attr} href=\"data:image/png;base64,{}\"/>",
            top_left.x,
            top_left.y,
            size.x,
            size.y,
            crate::raster::base64(&raster.png())
        );
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

// ---- PDF -----------------------------------------------------------------

/// A multi-page vector PDF. Text uses the built-in Helvetica font.
pub struct PdfWriter {
    pages: Vec<PageData>,
    /// The drawings' face (embedded, /F13) and letter width.
    setup: TextSetup,
}

impl Default for PdfWriter {
    fn default() -> Self {
        Self::with_setup(crate::font::setup())
    }
}

struct PageData {
    size: DVec2,
    content: String,
    images: Vec<Arc<Raster>>,
    setup: TextSetup,
    /// The glyphs of the drawings' face this page shows, and the
    /// character of each.
    glyphs: std::collections::BTreeMap<u16, char>,
    /// Those of the [`crate::font::fallback`] face (/F14): letters the
    /// drawings' face or the standard faces can't set, as λ.
    spare: std::collections::BTreeMap<u16, char>,
}

/// One page of a [`PdfWriter`], drawn in millimetres.
pub struct PdfPage<'a> {
    page: &'a mut PageData,
}

const PT: f64 = 72.0 / 25.4;

/// The standard PDF fonts, /F1 to /F12: each family plain, bold, italic,
/// bold italic.
const PDF_FONTS: [&str; 12] = [
    "Helvetica",
    "Helvetica-Bold",
    "Helvetica-Oblique",
    "Helvetica-BoldOblique",
    "Times-Roman",
    "Times-Bold",
    "Times-Italic",
    "Times-BoldItalic",
    "Courier",
    "Courier-Bold",
    "Courier-Oblique",
    "Courier-BoldOblique",
];

/// The /F number of a look's font.
fn pdf_font(look: &TextLook) -> usize {
    let family = match look.font {
        Font::Sans => 0,
        Font::Serif => 4,
        Font::Mono => 8,
    };
    family + usize::from(look.bold) + 2 * usize::from(look.italic) + 1
}

impl PdfWriter {
    pub fn new() -> Self {
        Self::default()
    }

    /// A document whose text is set as `setup` says.
    pub fn with_setup(setup: TextSetup) -> Self {
        Self {
            pages: vec![],
            setup,
        }
    }

    /// Start a page of `size` mm; draw on the returned canvas.
    pub fn page(&mut self, size: DVec2) -> PdfPage<'_> {
        // millimetre units, round line ends
        self.pages.push(PageData {
            size,
            content: format!("{PT:.5} 0 0 {PT:.5} 0 0 cm 1 J 1 j\n"),
            images: vec![],
            setup: self.setup.clone(),
            glyphs: Default::default(),
            spare: Default::default(),
        });
        PdfPage {
            page: self.pages.last_mut().expect("just pushed"),
        }
    }

    pub fn finish(self) -> Vec<u8> {
        let mut out: Vec<u8> = b"%PDF-1.4\n".to_vec();
        let mut offsets: Vec<usize> = Vec::new();
        // objects: 1 catalog, 2 pages, 3.. the fonts, then per page: the
        // page, its content and an (image, alpha mask) pair per image
        let mut next = 3 + PDF_FONTS.len();
        let ids: Vec<(usize, Vec<usize>)> = self
            .pages
            .iter()
            .map(|p| {
                let page = next;
                next += 2;
                let images = p
                    .images
                    .iter()
                    .map(|_| {
                        next += 2;
                        next - 2
                    })
                    .collect();
                (page, images)
            })
            .collect();
        let mut obj = |out: &mut Vec<u8>, body: &[u8]| {
            offsets.push(out.len());
            let id = offsets.len();
            out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        };
        let stream = |dict: &str, data: &[u8]| {
            let mut body = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
            body.extend_from_slice(data);
            body.extend_from_slice(b"\nendstream");
            body
        };
        obj(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
        let kids: Vec<String> = ids.iter().map(|(p, _)| format!("{p} 0 R")).collect();
        obj(
            &mut out,
            format!(
                "<< /Type /Pages /Kids [{}] /Count {} >>",
                kids.join(" "),
                ids.len()
            )
            .as_bytes(),
        );
        for font in PDF_FONTS {
            obj(
                &mut out,
                format!(
                    "<< /Type /Font /Subtype /Type1 /BaseFont /{font} /Encoding /WinAnsiEncoding >>"
                )
                .as_bytes(),
            );
        }
        let mut fonts: String = (0..PDF_FONTS.len())
            .map(|i| format!("/F{} {} 0 R ", i + 1, i + 3))
            .collect();
        // the drawings' own face, after the pages: `next` on
        let used: std::collections::BTreeMap<u16, char> = self
            .pages
            .iter()
            .flat_map(|p| p.glyphs.iter().map(|(g, c)| (*g, *c)))
            .collect();
        let face = self.setup.font.clone().filter(|_| !used.is_empty());
        if face.is_some() {
            let _ = write!(fonts, "/F{} {next} 0 R ", PDF_FONTS.len() + 1);
        }
        // the spare face's, after it
        let spare_used: std::collections::BTreeMap<u16, char> = self
            .pages
            .iter()
            .flat_map(|p| p.spare.iter().map(|(g, c)| (*g, *c)))
            .collect();
        let spare = crate::font::fallback().filter(|_| !spare_used.is_empty());
        let spare_at = next + if face.is_some() { 5 } else { 0 };
        if spare.is_some() {
            let _ = write!(fonts, "/F{} {spare_at} 0 R ", PDF_FONTS.len() + 2);
        }
        for (page, (id, images)) in self.pages.iter().zip(&ids) {
            let xobjects: String = images
                .iter()
                .enumerate()
                .map(|(k, img)| format!("/Im{k} {img} 0 R "))
                .collect();
            obj(
                &mut out,
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /Font << {fonts}>> /XObject << {xobjects}>> >> /Contents {} 0 R >>",
                    page.size.x * PT,
                    page.size.y * PT,
                    id + 1
                )
                .as_bytes(),
            );
            obj(&mut out, &stream("", page.content.as_bytes()));
            for (raster, img) in page.images.iter().zip(images) {
                let (rgb, alpha) = raster.split();
                let dict = |space: &str, mask: &str| {
                    format!(
                        "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /{space} /BitsPerComponent 8 /Filter /FlateDecode{mask}",
                        raster.width, raster.height
                    )
                };
                obj(
                    &mut out,
                    &stream(
                        &dict("DeviceRGB", &format!(" /SMask {} 0 R", img + 1)),
                        &crate::raster::deflate(&rgb),
                    ),
                );
                obj(
                    &mut out,
                    &stream(&dict("DeviceGray", ""), &crate::raster::deflate(&alpha)),
                );
            }
        }
        if let Some(f) = &face {
            for body in embedded_font(f, &used, next) {
                obj(&mut out, &body);
            }
        }
        if let Some(f) = spare {
            for body in embedded_font(f, &spare_used, spare_at) {
                obj(&mut out, &body);
            }
        }
        let xref = out.len();
        let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
        for o in &offsets {
            let _ = writeln!(tail, "{o:010} 00000 n ");
        }
        let _ = write!(
            tail,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1
        );
        out.extend_from_slice(tail.as_bytes());
        out
    }
}

/// The five objects of an embedded face, numbered from `first`: the
/// composite font, its descendant, the descriptor, the file and the map
/// from its glyphs back to characters (so the text can be searched and
/// copied). Glyph numbers are the codes, two bytes each.
fn embedded_font(
    f: &crate::font::DrawingFont,
    used: &std::collections::BTreeMap<u16, char>,
    first: usize,
) -> Vec<Vec<u8>> {
    let k = 1000.0 / f.units;
    let name = &f.ps_name;
    let widths: String = used
        .iter()
        .map(|(g, c)| format!("{g} [{:.0}] ", f64::from(f.glyph(*c).1) * k))
        .collect();
    let (kind, file, map) = if f.truetype {
        ("CIDFontType2", "FontFile2", " /CIDToGIDMap /Identity")
    } else {
        ("CIDFontType0", "FontFile3", "")
    };
    let mut cmap = String::from(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def /CMapType 2 def\n\
         1 begincodespacerange <0000> <FFFF> endcodespacerange\n",
    );
    let pairs: Vec<(&u16, &char)> = used.iter().collect();
    for chunk in pairs.chunks(100) {
        let _ = writeln!(cmap, "{} beginbfchar", chunk.len());
        for (g, c) in chunk {
            let mut u = [0u16; 2];
            let hex: String = c
                .encode_utf16(&mut u)
                .iter()
                .map(|w| format!("{w:04X}"))
                .collect();
            let _ = writeln!(cmap, "<{g:04X}> <{hex}>");
        }
        cmap.push_str("endbfchar\n");
    }
    cmap.push_str("endcmap CMapName currentdict /CMap defineresource pop end end");
    let stream = |dict: &str, data: &[u8]| {
        let mut body = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
        body.extend_from_slice(data);
        body.extend_from_slice(b"\nendstream");
        body
    };
    let packed = crate::raster::deflate(&f.bytes);
    vec![
        format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R >>",
            first + 1,
            first + 4
        )
        .into_bytes(),
        format!(
            "<< /Type /Font /Subtype /{kind} /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {} 0 R /DW 500 /W [{widths}]{map} >>",
            first + 2
        )
        .into_bytes(),
        format!(
            "<< /Type /FontDescriptor /FontName /{name} /Flags 4 /FontBBox [{:.0} {:.0} {:.0} {:.0}] /ItalicAngle 0 /Ascent {:.0} /Descent {:.0} /CapHeight {:.0} /StemV 80 /{file} {} 0 R >>",
            f.bbox[0] * k,
            f.bbox[1] * k,
            f.bbox[2] * k,
            f.bbox[3] * k,
            f.ascent * k,
            f.descent * k,
            f.cap_height * k,
            first + 3
        )
        .into_bytes(),
        stream(
            &if f.truetype {
                format!("/Length1 {} /Filter /FlateDecode", f.bytes.len())
            } else {
                "/Subtype /OpenType /Filter /FlateDecode".to_string()
            },
            &packed,
        ),
        stream("", cmap.as_bytes()),
    ]
}

fn pdf_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('(');
    for c in s.chars() {
        match c {
            '(' | ')' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            ' '..='~' => out.push(c),
            // Latin-1 letters and signs (², °, é) are the same in WinAnsi
            '\u{a0}'..='\u{ff}' => {
                let _ = write!(out, "\\{:03o}", c as u32);
            }
            _ => out.push('?'),
        }
    }
    out.push(')');
    out
}

impl PdfPage<'_> {
    /// A stroked polyline; `color` sets the stroke colour (`G` or `RG`).
    fn stroke(&mut self, pts: &[DVec2], s: Stroke, color: &str) {
        if pts.len() < 2 {
            return;
        }
        let c = &mut self.page.content;
        let _ = write!(c, "{color} {:.3} w ", s.width);
        match s.dash {
            Some([a, b]) => {
                let _ = write!(c, "[{a} {b}] 0 d ");
            }
            None => c.push_str("[] 0 d "),
        }
        for (i, p) in pts.iter().enumerate() {
            let _ = write!(
                c,
                "{:.3} {:.3} {} ",
                p.x,
                p.y,
                if i == 0 { "m" } else { "l" }
            );
        }
        c.push_str("S\n");
    }

    /// A filled polygon; `color` sets the fill colour (`g` or `rg`).
    fn filled(&mut self, pts: &[DVec2], color: &str) {
        if pts.len() < 3 {
            return;
        }
        let c = &mut self.page.content;
        let _ = write!(c, "{color} ");
        for (i, p) in pts.iter().enumerate() {
            let _ = write!(
                c,
                "{:.3} {:.3} {} ",
                p.x,
                p.y,
                if i == 0 { "m" } else { "l" }
            );
        }
        c.push_str("h f\n");
    }

    fn pdf_text(&mut self, at: DVec2, text: &str, anchor: Anchor, angle: f64, look: &TextLook) {
        // set at the em whose capitals stand the look's size high
        let size = self.page.setup.em(look.size, look.font);
        let w = look.width(text);
        let along = match anchor {
            Anchor::Start => 0.0,
            Anchor::Middle => -w / 2.0,
            Anchor::End => -w,
        };
        // baseline sits a little below the middle of capital letters
        let (dir, up) = (DVec2::from_angle(angle), DVec2::from_angle(angle).perp());
        let stretch = self.page.setup.stretch * look.stretch;
        let user = self.page.setup.face(look.font).cloned();
        // what the standard faces set: Latin-1 (WinAnsi); a text with
        // other letters (č, λ) is set in the spare face whole
        let latin = |c: char| matches!(c, ' '..='~' | '\u{a0}'..='\u{ff}');
        let spare = crate::font::fallback();
        let whole_spare = user.is_none() && spare.is_some() && !text.chars().all(latin);
        let Some(face) = user.or_else(|| spare.filter(|_| whole_spare).cloned()) else {
            let o = at + dir * along - up * size * 0.35;
            let color = match look.rgb {
                Some([r, g, b]) => format!("{r:.3} {g:.3} {b:.3} rg"),
                None => "0 g".into(),
            };
            // letters `stretch` wide: the text's own x axis that long
            let _ = writeln!(
                self.page.content,
                "{color} BT /F{} {size:.3} Tf {:.5} {:.5} {:.5} {:.5} {:.3} {:.3} Tm {} Tj ET",
                pdf_font(look),
                dir.x * stretch,
                dir.y * stretch,
                up.x,
                up.y,
                o.x,
                o.y,
                pdf_string(text)
            );
            return;
        };
        // the drawings' own face: by its glyphs, its capitals' middle on
        // the point; one weight and no slant in the file, so bold is the
        // letters outlined as well as filled and italic is a lean. What
        // it lacks (λ) runs in the spare face on the same baseline
        let o = if whole_spare {
            at + dir * along - up * size * 0.35
        } else {
            at + dir * along - up * size * face.cap_height / face.units / 2.0
        };
        let (fill, line) = match look.rgb {
            Some([r, g, b]) => (
                format!("{r:.3} {g:.3} {b:.3} rg"),
                format!("{r:.3} {g:.3} {b:.3} RG"),
            ),
            None => ("0 g".into(), "0 G".into()),
        };
        let bold = if look.bold {
            format!("{line} {:.4} w [] 0 d 2 Tr ", size * 0.035)
        } else {
            String::new()
        };
        let lean = if look.italic { dir * 0.2 } else { DVec2::ZERO };
        let own = if whole_spare {
            PDF_FONTS.len() + 2
        } else {
            PDF_FONTS.len() + 1
        };
        // runs of one face each: (spare?, glyph codes, advance mm)
        let mut runs: Vec<(bool, String, f64)> = vec![];
        for c in text.chars() {
            let other = !whole_spare && face.falls_back(c);
            let (g, adv, units) = match spare {
                Some(f) if other => {
                    let (g, a) = f.glyph(c);
                    self.page.spare.entry(g).or_insert(c);
                    (g, a, f.units)
                }
                _ => {
                    let (g, a) = face.glyph(c);
                    if whole_spare {
                        self.page.spare.entry(g).or_insert(c);
                    } else {
                        self.page.glyphs.entry(g).or_insert(c);
                    }
                    (g, a, face.units)
                }
            };
            if runs.last().is_none_or(|r| r.0 != other) {
                runs.push((other, String::new(), 0.0));
            }
            let r = runs.last_mut().expect("just pushed");
            let _ = write!(r.1, "{g:04X}");
            r.2 += f64::from(adv) / units * size;
        }
        let mut x = 0.0;
        for (other, codes, adv) in runs {
            let p = o + dir * x * stretch;
            x += adv;
            let _ = writeln!(
                self.page.content,
                "q {fill} {bold}BT /F{} {size:.3} Tf {:.5} {:.5} {:.5} {:.5} {:.3} {:.3} Tm <{codes}> Tj ET Q",
                if other { PDF_FONTS.len() + 2 } else { own },
                dir.x * stretch,
                dir.y * stretch,
                up.x + lean.x,
                up.y + lean.y,
                p.x,
                p.y,
            );
        }
    }
}

impl Canvas for PdfPage<'_> {
    fn line(&mut self, pts: &[DVec2], s: Stroke) {
        self.stroke(pts, s, &format!("{:.3} G", s.gray));
    }

    fn line_rgb(&mut self, pts: &[DVec2], s: Stroke, [r, g, b]: [f32; 3]) {
        self.stroke(pts, s, &format!("{r:.3} {g:.3} {b:.3} RG"));
    }

    fn fill(&mut self, pts: &[DVec2], gray: f64) {
        self.filled(pts, &format!("{gray:.3} g"));
    }

    fn fill_rgb(&mut self, pts: &[DVec2], [r, g, b]: [f32; 3]) {
        self.filled(pts, &format!("{r:.3} {g:.3} {b:.3} rg"));
    }

    fn text_angle(&mut self, at: DVec2, size: f64, text: &str, anchor: Anchor, angle: f64) {
        let look = TextLook {
            size,
            ..TextLook::default()
        };
        self.pdf_text(at, text, anchor, angle, &look);
    }

    fn styled_text(&mut self, at: DVec2, text: &str, anchor: Anchor, angle: f64, look: &TextLook) {
        self.pdf_text(at, text, anchor, angle, look);
    }

    fn image(&mut self, lo: DVec2, hi: DVec2, clip: Option<(DVec2, DVec2)>, raster: &Arc<Raster>) {
        let k = self.page.images.len();
        self.page.images.push(raster.clone());
        let c = &mut self.page.content;
        c.push_str("q ");
        if let Some((a, b)) = clip {
            let _ = write!(
                c,
                "{:.3} {:.3} {:.3} {:.3} re W n ",
                a.x,
                a.y,
                b.x - a.x,
                b.y - a.y
            );
        }
        let size = hi - lo;
        let _ = writeln!(
            c,
            "{:.4} 0 0 {:.4} {:.3} {:.3} cm /Im{k} Do Q",
            size.x, size.y, lo.x, lo.y
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_has_a_valid_xref() {
        let mut pdf = PdfWriter::new();
        {
            let mut p = pdf.page(DVec2::new(420.0, 297.0));
            p.rect(DVec2::splat(10.0), DVec2::new(410.0, 287.0), CUT);
            p.text(DVec2::new(20.0, 20.0), 3.0, "Plan (1:100)", Anchor::Start);
        }
        pdf.page(DVec2::new(210.0, 297.0));
        let bytes = pdf.finish();
        let s = String::from_utf8_lossy(&bytes);
        assert!(s.starts_with("%PDF-1.4"));
        assert!(s.contains("/Count 2"));
        assert!(s.contains("(Plan \\(1:100\\)) Tj"));
        // every xref offset points at its object
        let xref_at: usize = s
            .rsplit("startxref\n")
            .next()
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let table = &s[xref_at..];
        for (i, line) in table.lines().skip(3).take(7).enumerate() {
            let off: usize = line[..10].parse().unwrap();
            assert!(
                s[off..].starts_with(&format!("{} 0 obj", i + 1)),
                "object {}",
                i + 1
            );
        }
    }

    fn ubuntu(stretch: f64) -> TextSetup {
        let f = crate::font::DrawingFont::parse(epaint_default_fonts::UBUNTU_LIGHT.to_vec())
            .expect("a font");
        TextSetup {
            font: Some(Arc::new(f)),
            stretch,
        }
    }

    #[test]
    fn a_face_from_a_file_is_measured_by_its_letters() {
        let s = ubuntu(1.0);
        let f = s.font.as_ref().unwrap();
        assert_eq!(f.family, "Ubuntu");
        assert!(f.truetype && f.units == 1000.0);
        // an i is narrower than an m; Slovak letters are in it
        assert!(f.width("i", 10.0) < f.width("m", 10.0) / 2.0);
        assert_ne!(f.glyph('č').0, 0);
        assert!((f.width("Kuchyňa", 2.5) - 2.0 * f.width("Kuchyňa", 1.25)).abs() < 1e-9);
    }

    #[test]
    fn a_pdf_carries_the_face_and_narrows_the_letters() {
        let mut pdf = PdfWriter::with_setup(ubuntu(0.7));
        {
            let mut p = pdf.page(DVec2::new(210.0, 297.0));
            p.text(DVec2::new(20.0, 20.0), 3.0, "Kúpeľňa č. 2", Anchor::Start);
            let serif = TextLook {
                font: Font::Serif,
                ..TextLook::default()
            };
            p.styled_text(DVec2::new(20.0, 40.0), "Times", Anchor::Start, 0.0, &serif);
        }
        let bytes = pdf.finish();
        let s = String::from_utf8_lossy(&bytes);
        // the user's face by glyph numbers, 70 % wide, set so its capitals
        // stand 3 mm high; Times as before, as wide, capitals 2.5 mm
        let f = ubuntu(0.7).font.unwrap();
        let em = 3.0 * f.units / f.cap_height;
        assert!(
            s.contains(&format!("/F13 {em:.3} Tf 0.70000 0.00000 0.00000 1.00000")),
            "{s}"
        );
        let times = 2.5 / crate::font::SERIF_CAP;
        assert!(s.contains(&format!("/F5 {times:.3} Tf 0.70000 0.00000")));
        assert!(s.contains("(Times) Tj"));
        assert!(s.contains("/Subtype /Type0 /BaseFont /Ubuntu-Light /Encoding /Identity-H"));
        assert!(s.contains("/FontFile2") && s.contains("/CIDToGIDMap /Identity"));
        // ľ is found again by a search: its glyph maps back to U+013E
        assert!(s.contains("> <013E>"));
        // every object where the table says
        let xref = s.rfind("startxref").unwrap();
        let at: usize = s[xref + 9..]
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(bytes[at..].starts_with(b"xref"));
        // no face used, none carried
        let mut plain = PdfWriter::with_setup(ubuntu(1.0));
        plain.page(DVec2::new(210.0, 297.0));
        assert!(!String::from_utf8_lossy(&plain.finish()).contains("/Type0"));
    }

    /// λ in a face without it, or in the standard faces, is set in the
    /// spare face, not a box or a "?" (George 2026-12-15).
    #[test]
    fn letters_a_face_lacks_are_set_in_the_spare_face() {
        let lambda = "Hydroizolácia – fólia PVC, λ = 0,160 W/(m·K)";
        // the drawings' face without λ: its own letters and the spare λ
        let f = crate::font::DrawingFont::parse(epaint_default_fonts::UBUNTU_LIGHT.to_vec())
            .expect("a font")
            .without('λ');
        assert!(f.falls_back('λ') && !f.falls_back('a'));
        // λ measured in the spare face, not as two spaces
        let spare = crate::font::fallback().expect("the spare face");
        let w = f.width("λ", 10.0);
        assert!((w - spare.width("λ", 10.0)).abs() < 1e-9, "{w}");
        let mut pdf = PdfWriter::with_setup(TextSetup {
            font: Some(Arc::new(f)),
            stretch: 1.0,
        });
        pdf.page(DVec2::new(210.0, 297.0))
            .text(DVec2::new(20.0, 20.0), 3.0, lambda, Anchor::Start);
        let s = String::from_utf8_lossy(&pdf.finish()).to_string();
        assert!(s.contains("/F13 ") && s.contains("/F14 "), "{s}");
        assert!(s.contains("> <03BB>"), "λ found again by a search");
        assert!(!s.contains("<0000> <03BB>"), "λ not the missing glyph");
        // two faces carried, every object where the table says
        assert_eq!(s.matches("/Subtype /Type0").count(), 2);
        // no face: Helvetica for Latin-1, the spare face for a text it
        // can't set, whole
        let mut pdf = PdfWriter::with_setup(TextSetup::default());
        {
            let mut p = pdf.page(DVec2::new(210.0, 297.0));
            p.text(DVec2::new(20.0, 20.0), 3.0, "Izba", Anchor::Start);
            p.text(DVec2::new(20.0, 30.0), 3.0, lambda, Anchor::Start);
        }
        let s = String::from_utf8_lossy(&pdf.finish()).to_string();
        assert!(s.contains("(Izba) Tj"));
        assert!(!s.contains("/F13 ") && s.contains("/F14 "), "{s}");
        assert!(!s.contains("Hydroizol"), "not in Helvetica with a ?");
        assert!(
            s.contains("> <03BB>") && s.contains("> <2013>"),
            "λ and the dash"
        );
        assert_eq!(s.matches("/Subtype /Type0").count(), 1);
    }

    #[test]
    fn an_svg_names_and_carries_the_face() {
        let mut c = SvgCanvas::with_setup(DVec2::new(100.0, 100.0), ubuntu(0.7));
        c.text(DVec2::new(10.0, 90.0), 3.0, "Izba", Anchor::Middle);
        let s = c.finish();
        assert!(s.contains("@font-face { font-family: 'Ubuntu'; src: url(data:font/ttf;base64,"));
        assert!(s.contains(
            "<text transform=\"translate(10.000 10.000) rotate(-0.000) scale(0.7 1)\" font-family=\"'Ubuntu', "
        ));
        // without a setup: as it was
        let mut c = SvgCanvas::with_setup(DVec2::new(100.0, 100.0), TextSetup::default());
        c.text(DVec2::new(10.0, 90.0), 3.0, "Izba", Anchor::Middle);
        let s = c.finish();
        assert!(s.contains(
            "<text x=\"10.000\" y=\"10.000\" font-family=\"Helvetica, Arial, sans-serif\""
        ));
        assert!(!s.contains("@font-face"));
    }
}
