//! Temporary dimensions while drawing (George 2026-12-07: "aj pri kreslení
//! dočasné kóty od už nakreslených nosných častí"). As Revit shows them
//! as geometry is created: while any model or drafting tool is active in a
//! plan, the point being placed (or the ghost of what a click would place)
//! is measured to the nearest construction already drawn on that level
//! (walls by the faces the view strip's *Measure from* names, the core's
//! by default; columns; grid lines) on each side, square to it.
//!
//! Typing a number sets the distance on the nearest side (Tab goes on to
//! the next side): the point moves along that side's line to make it true,
//! Enter places it, Backspace takes back, Esc clears.
//!
//! Speed: the lines measured to are gathered once per model revision,
//! level and *Measure from* (a thread-local cache), so a frame only casts
//! four rays through them, with nothing searched past [`REACH`].

use crate::planview::Tool;
use creabim_core::walls::{self, WallRef};
use creabim_core::{ElementId, ElementKind, Model};
use eframe::egui::{self, Color32, Painter, Rect, Stroke, Vec2};
use glam::DVec2;
use std::cell::RefCell;
use std::rc::Rc;

/// How far a side is measured, m: past it the side shows nothing.
pub const REACH: f64 = 30.0;

/// One dimension from what is being placed to the construction beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawDim {
    /// Which side (0 +u, 1 −u, 2 +v, 3 −v of the frame).
    pub side: usize,
    /// Unit, from the point toward the construction.
    pub dir: DVec2,
    /// On what is placed, and on the construction.
    pub a: DVec2,
    pub b: DVec2,
    pub value: f64,
}

/// What is typed into the dimensions while drawing, and on which side.
#[derive(Clone, Debug, Default)]
pub struct DrawDims {
    pub typed: String,
    /// The side typing goes to: chosen by Tab, else the nearest one when
    /// typing starts.
    pub side: Option<usize>,
    /// Several hosts under the pointer: Tab goes through them instead.
    pub host_many: bool,
    /// The dimensions were shown in the last frame (Tab is theirs).
    pub shown: bool,
    /// Tab presses taken before egui saw them (app.rs), for the next frame.
    pub tabs: usize,
    /// The tool they were shown for: another one starts afresh.
    pub tool: Option<Tool>,
    /// What a click places, around its point (offsets along the frame:
    /// u min, u max, v min, v max), kept while a value is typed so the
    /// ghost is not worked out twice a frame.
    pub extent: Option<[f64; 4]>,
}

impl DrawDims {
    pub fn typing(&self) -> bool {
        !self.typed.is_empty()
    }

    pub fn clear(&mut self) {
        self.typed.clear();
        self.side = None;
        self.extent = None;
    }

    /// The typed distance, metres (0 sets it flush).
    pub fn value(&self) -> Option<f64> {
        let t = self.typed.trim();
        (!t.is_empty())
            .then(|| crate::units::parse(t))
            .flatten()
            .filter(|v| *v >= 0.0)
    }

    /// Tab: typing goes to the next side shown.
    pub fn next_side(&mut self, dims: &[DrawDim]) {
        if dims.is_empty() {
            return;
        }
        let mut sides: Vec<usize> = dims.iter().map(|d| d.side).collect();
        sides.sort_unstable();
        self.side = Some(match self.side {
            Some(s) => *sides.iter().find(|x| **x > s).unwrap_or(&sides[0]),
            None => nearest(dims).map_or(sides[0], |d| d.side),
        });
    }

    /// The dimension typing goes to.
    pub fn target<'a>(&self, dims: &'a [DrawDim]) -> Option<&'a DrawDim> {
        match self.side {
            Some(s) => dims.iter().find(|d| d.side == s),
            None => nearest(dims),
        }
    }

    /// Where the point `p` goes for the typed value: moved along the
    /// target's line by what the value differs from it.
    pub fn moved(&self, p: DVec2, dims: &[DrawDim]) -> DVec2 {
        match (self.value(), self.target(dims)) {
            (Some(v), Some(d)) => p + d.dir * (d.value - v),
            _ => p,
        }
    }

    /// This frame's keys, in the pane under the pointer: digits go in,
    /// Backspace takes back, Esc clears, Enter (true) places. Tab is taken
    /// before egui sees it (app.rs), as the tracker's. Keys used are
    /// consumed so no shortcut sees them.
    pub fn keys(&mut self, ctx: &egui::Context, dims: &[DrawDim]) -> bool {
        if ctx.egui_wants_keyboard_input() || dims.is_empty() && !self.typing() {
            return false;
        }
        let typing = self.typing();
        let (text, back, esc, enter) = ctx.input_mut(|i| {
            let mut text = String::new();
            i.events.retain(|e| match e {
                egui::Event::Text(t) if !t.is_empty() && t.chars().all(accepts) => {
                    text.push_str(t);
                    false
                }
                _ => true,
            });
            let back = typing && i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace);
            let esc = (typing || self.side.is_some())
                && i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
            let enter = typing && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
            (text, back, esc, enter)
        });
        if esc {
            self.clear();
            return false;
        }
        if back {
            self.typed.pop();
        }
        if !text.is_empty() {
            if !typing && self.side.is_none() {
                self.side = nearest(dims).map(|d| d.side);
            }
            for c in text.chars() {
                self.typed.push(if c == ',' { '.' } else { c });
            }
        }
        enter && self.value().is_some()
    }
}

/// Characters typed into a dimension: a number (letters, the space bar
/// and the minus stay the tools' keys).
fn accepts(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '.' | ',')
}

fn nearest(dims: &[DrawDim]) -> Option<&DrawDim> {
    dims.iter().min_by(|a, b| a.value.total_cmp(&b.value))
}

/// Tools that place something in a plan: everything but selecting,
/// annotating, measuring and the views' own marks.
pub fn shows(tool: Tool) -> bool {
    !matches!(
        tool,
        Tool::Select
            | Tool::Dimension
            | Tool::Tag
            | Tool::Angle
            | Tool::Radius
            | Tool::Diameter
            | Tool::ArcLength
            | Tool::Note
            | Tool::Text
            | Tool::SpotLevel
            | Tool::EdgeLevel
            | Tool::Measure
            | Tool::Trim
            | Tool::Align
            | Tool::Slope
            | Tool::PipeSizes
            | Tool::Callout
            | Tool::Section
            | Tool::Elevation
            | Tool::Level
            | Tool::Guide
            // measured from the house's outline already (George 2026-12-03)
            | Tool::Paving
            | Tool::Existing
            | Tool::Terrain
    )
}

/// A door, window, hole or niche: measured along its wall only, by its
/// sides, as Revit's.
pub fn along_host(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Door | Tool::Window | Tool::Opening | Tool::Niche
    )
}

/// A segment measured to, and its unit direction.
#[derive(Clone, Debug)]
struct Seg {
    owner: ElementId,
    a: DVec2,
    b: DVec2,
    d: DVec2,
}

/// A wall's or column's body in plan, to leave out what the point stands
/// in: a strip along `d` from `o`, `len` long, `lo`..`hi` across.
#[derive(Clone, Debug)]
struct Body {
    owner: ElementId,
    o: DVec2,
    d: DVec2,
    len: f64,
    lo: f64,
    hi: f64,
}

impl Body {
    fn holds(&self, p: DVec2) -> bool {
        let w = p - self.o;
        let s = w.dot(self.d);
        let t = w.dot(self.d.perp());
        (-1e-4..=self.len + 1e-4).contains(&s) && (self.lo - 1e-4..=self.hi + 1e-4).contains(&t)
    }
}

/// The lines of one level, measured to.
#[derive(Debug, Default)]
pub struct Lines {
    segs: Vec<Seg>,
    bodies: Vec<Body>,
}

type Key = (usize, u64, usize, ElementId, WallRef);

thread_local! {
    static CACHE: RefCell<Option<(Key, Rc<Lines>)>> = const { RefCell::new(None) };
}

/// [`gather`], kept while the model, the level and *Measure from* stay
/// the same.
pub fn lines(model: &Model, level: ElementId, wref: WallRef) -> Rc<Lines> {
    let key: Key = (
        model as *const Model as usize,
        model.revision(),
        model.iter().count(),
        level,
        wref,
    );
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some((k, l)) = c.as_ref() {
            if *k == key {
                return l.clone();
            }
        }
        let _p = crate::app::Perf::new("draw dims: lines");
        let l = Rc::new(gather(model, level, wref));
        *c = Some((key, l.clone()));
        l
    })
}

/// The construction on `level` measured to: walls by the lines `wref`
/// names (run on by half their thickness at each end, so a corner's
/// faces meet), columns by their outline (not the insulation round one or
/// the XPS on a wall, George 2026-11-22), and grid lines.
pub fn gather(model: &Model, level: ElementId, wref: WallRef) -> Lines {
    let mut out = Lines::default();
    for e in model.iter() {
        match &e.kind {
            ElementKind::Grid(g) if g.start.distance(g.end) > 1e-6 => out.segs.push(Seg {
                owner: e.id,
                a: g.start,
                b: g.end,
                d: (g.end - g.start).normalize(),
            }),
            ElementKind::Wall(w) if w.level == level && w.length() > 1e-6 => {
                if w.curtain.is_some() && w.thickness < 1e-6 {
                    continue;
                }
                let d = w.direction();
                let n = d.perp();
                let run = d * (w.thickness / 2.0);
                for o in walls::ref_offsets(model, w, wref) {
                    out.segs.push(Seg {
                        owner: e.id,
                        a: w.start + n * o - run,
                        b: w.end + n * o + run,
                        d,
                    });
                }
                let t = w.thickness / 2.0;
                out.bodies.push(Body {
                    owner: e.id,
                    o: w.start,
                    d,
                    len: w.length(),
                    lo: -t,
                    hi: t,
                });
            }
            ElementKind::Column(c)
                if c.level == level
                    && c.piece.is_none()
                    && !c.in_wall.as_ref().is_some_and(|w| w.of.is_some()) =>
            {
                let pts = c.outline();
                for i in 0..pts.len() {
                    let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                    if a.distance(b) > 1e-6 {
                        out.segs.push(Seg {
                            owner: e.id,
                            a,
                            b,
                            d: (b - a).normalize(),
                        });
                    }
                }
                if let Some(first) = pts.first() {
                    let (lo, hi) = pts
                        .iter()
                        .fold((*first, *first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
                    out.bodies.push(Body {
                        owner: e.id,
                        o: DVec2::new(lo.x, (lo.y + hi.y) / 2.0),
                        d: DVec2::X,
                        len: hi.x - lo.x,
                        lo: (lo.y - hi.y) / 2.0,
                        hi: (hi.y - lo.y) / 2.0,
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// The frame the sides are along: the plan's axes, or the line being
/// drawn from `from` and its square when that is at an angle.
pub fn frame(from: Option<DVec2>, p: DVec2) -> (DVec2, DVec2) {
    if let Some(a) = from {
        let d = (p - a).normalize_or_zero();
        let off_axis = d.x.abs().min(d.y.abs()) > 1e-3;
        if d != DVec2::ZERO && off_axis {
            return (d, d.perp());
        }
    }
    (DVec2::X, DVec2::Y)
}

/// What is placed at `p`, measured to `lines` on each side of the frame
/// `(u, v)`; `extent` is what is placed round `p` (u min, u max, v min,
/// v max). `sides` limits it to some sides (0 +u, 1 −u, 2 +v, 3 −v).
pub fn measure(
    lines: &Lines,
    p: DVec2,
    (u, v): (DVec2, DVec2),
    extent: [f64; 4],
    sides: &[usize],
) -> Vec<DrawDim> {
    // not to the wall or column it stands in
    let inside: Vec<ElementId> = lines
        .bodies
        .iter()
        .filter(|b| b.holds(p))
        .map(|b| b.owner)
        .collect();
    let [u0, u1, v0, v1] = extent;
    let (um, vm) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0);
    let mut out = vec![];
    for &side in sides {
        let (dir, from) = match side {
            0 => (u, p + u * u1 + v * vm),
            1 => (-u, p + u * u0 + v * vm),
            2 => (v, p + v * v1 + u * um),
            _ => (-v, p + v * v0 + u * um),
        };
        let hit = lines
            .segs
            .iter()
            .filter(|s| s.d.dot(dir).abs() < 1e-2 && !inside.contains(&s.owner))
            .filter_map(|s| ray_hit(from, dir, s.a, s.b))
            .filter(|t| *t > 5e-4 && *t <= REACH)
            .min_by(|x, y| x.total_cmp(y));
        if let Some(t) = hit {
            out.push(DrawDim {
                side,
                dir,
                a: from,
                b: from + dir * t,
                value: t,
            });
        }
    }
    out
}

/// Where the ray from `p` along unit `d` first crosses `a`–`b`.
fn ray_hit(p: DVec2, d: DVec2, a: DVec2, b: DVec2) -> Option<f64> {
    let e = b - a;
    let den = d.perp_dot(e);
    if den.abs() < 1e-12 {
        return None;
    }
    let w = a - p;
    let t = w.perp_dot(e) / den;
    let s = w.perp_dot(d) / den;
    (t > 1e-6 && (-1e-9..=1.0 + 1e-9).contains(&s)).then_some(t)
}

/// The extent of a ghost round `p` in the frame: its points' reach along
/// `u` and `v` from `p`.
pub fn extent_of(
    points: impl Iterator<Item = DVec2>,
    p: DVec2,
    (u, v): (DVec2, DVec2),
) -> Option<[f64; 4]> {
    let mut e: Option<[f64; 4]> = None;
    for q in points {
        let (s, t) = ((q - p).dot(u), (q - p).dot(v));
        e = Some(match e {
            None => [s, s, t, t],
            Some([a, b, c, d]) => [a.min(s), b.max(s), c.min(t), d.max(t)],
        });
    }
    e
}

/// Draw the dimensions: thin dashed blue lines with their ends dotted and
/// the value on a chip at the middle, as the selected elements' temporary
/// dimensions; the side typed into shows what is typed on a white chip.
pub fn draw(
    painter: &Painter,
    xf: &crate::planview::Xf,
    dims: &[DrawDim],
    state: &DrawDims,
    dark: bool,
) {
    let ink = if dark {
        Color32::from_rgb(120, 170, 245)
    } else {
        Color32::from_rgb(30, 100, 200)
    };
    let target = state
        .target(dims)
        .map(|d| d.side)
        .filter(|_| state.typing() || state.side.is_some());
    let mut taken: Vec<Rect> = crate::tempdims::chips_taken(painter.ctx());
    let before = taken.len();
    for d in dims {
        let (p, q) = (xf.to_screen(d.a), xf.to_screen(d.b));
        if p.distance(q) < 2.0 {
            continue;
        }
        painter.extend(egui::Shape::dashed_line(
            &[p, q],
            Stroke::new(1.0, ink),
            6.0,
            3.0,
        ));
        for e in [p, q] {
            painter.circle_filled(e, 2.0, ink);
        }
        // a short witness tick across the line at the construction
        let n = (q - p).normalized().rot90() * 5.0;
        painter.line_segment([q - n, q + n], Stroke::new(1.0, ink));
        let on = target == Some(d.side);
        let text = if on && state.typing() {
            format!("{}|", state.typed.replace('.', ","))
        } else {
            bare(d.value)
        };
        let (ground, ink_text) = if on && state.typing() {
            (Color32::WHITE, Color32::from_rgb(10, 30, 80))
        } else {
            (Color32::from_rgb(20, 80, 175), Color32::WHITE)
        };
        let galley = painter.layout_no_wrap(text, egui::FontId::proportional(12.5), ink_text);
        let size = galley.size() + Vec2::new(10.0, 5.0);
        let r = Rect::from_center_size(p + (q - p) / 2.0, size);
        // clear of the values already drawn (George 2026-12-07)
        let r = r.translate(crate::tempdims::clear_of(r, q - p, &taken));
        taken.push(r);
        painter.rect_filled(r, 3.0, ground);
        if on {
            painter.rect_stroke(
                r.expand(1.5),
                4.0,
                Stroke::new(1.5, ink),
                egui::StrokeKind::Outside,
            );
        }
        painter.galley(r.min + Vec2::new(5.0, 2.5), galley, ink_text);
    }
    crate::tempdims::chips_add(painter.ctx(), &taken[before..]);
}

/// A length's number alone, in the project's units.
fn bare(metres: f64) -> String {
    let s = crate::units::len(metres);
    let unit = format!(" {}", crate::units::symbol());
    s.strip_suffix(&unit).map(str::to_string).unwrap_or(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall_lines() -> Lines {
        // two walls along Y at x = 0 and x = 5, faces ±0.15
        let mut l = Lines::default();
        for x in [0.0, 5.0] {
            let owner = ElementId::new();
            for o in [-0.15, 0.15] {
                l.segs.push(Seg {
                    owner,
                    a: DVec2::new(x + o, -1.0),
                    b: DVec2::new(x + o, 10.0),
                    d: DVec2::Y,
                });
            }
            l.bodies.push(Body {
                owner,
                o: DVec2::new(x, -1.0),
                d: DVec2::Y,
                len: 11.0,
                lo: -0.15,
                hi: 0.15,
            });
        }
        l
    }

    #[test]
    fn measures_to_nearest_faces() {
        let l = wall_lines();
        let dims = measure(
            &l,
            DVec2::new(2.0, 3.0),
            (DVec2::X, DVec2::Y),
            [0.0; 4],
            &[0, 1, 2, 3],
        );
        assert_eq!(dims.len(), 2);
        let right = dims.iter().find(|d| d.side == 0).unwrap();
        let left = dims.iter().find(|d| d.side == 1).unwrap();
        assert!((right.value - 2.85).abs() < 1e-9);
        assert!((left.value - 1.85).abs() < 1e-9);
    }

    #[test]
    fn not_to_the_wall_it_stands_in() {
        let l = wall_lines();
        let dims = measure(
            &l,
            DVec2::new(0.0, 3.0),
            (DVec2::X, DVec2::Y),
            [0.0; 4],
            &[0, 1],
        );
        assert_eq!(dims.len(), 1);
        assert!((dims[0].value - 4.85).abs() < 1e-9);
    }

    #[test]
    fn typed_value_moves_the_point() {
        let l = wall_lines();
        let p = DVec2::new(2.0, 3.0);
        // a box 0.4 wide round the point
        let dims = measure(
            &l,
            p,
            (DVec2::X, DVec2::Y),
            [-0.2, 0.2, -0.2, 0.2],
            &[0, 1, 2, 3],
        );
        let s = DrawDims {
            side: Some(1),
            typed: "500".into(),
            ..Default::default()
        };
        let q = s.moved(p, &dims);
        // left side of the box 500 mm from the left wall's face at 0,15 m
        assert!((q.x - 0.2 - 0.15 - 0.5).abs() < 1e-9, "{q}");
        assert!((q.y - 3.0).abs() < 1e-9);
    }

    #[test]
    fn tab_goes_round_the_sides() {
        let l = wall_lines();
        let dims = measure(
            &l,
            DVec2::new(2.0, 3.0),
            (DVec2::X, DVec2::Y),
            [0.0; 4],
            &[0, 1, 2, 3],
        );
        let mut s = DrawDims::default();
        s.next_side(&dims);
        assert_eq!(s.side, Some(1)); // nearest first
        s.next_side(&dims);
        assert_eq!(s.side, Some(0));
        s.next_side(&dims);
        assert_eq!(s.side, Some(1));
    }
}
