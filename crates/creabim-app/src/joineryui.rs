//! The window and door editor (PilonDesigner's `frameeditor.ts`): the
//! opening drawn from outside or inside, a click picks a field to set
//! how it opens, what fills it and how large it is; the Mullion and
//! Transom tools split the field clicked where it is clicked. The
//! opening symbols are STN 01 3420's: a triangle's point is at the
//! hinges.

use super::CreaBimApp;
use creabim_core::headshape;
use creabim_core::joinery::{
    division_of, sash_symbol, DoorLayout, DoorSpec, Field, FrameNode, Glass, GlassBuild, GlassKind,
    GlassSafety, GlazingLayout, Sash, SideLights,
};
use creabim_core::{ElementId, ElementKind, LeafOp, OpeningKind, Transaction};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Select,
    Mullion,
    Transom,
}

/// The editor's state while it is open.
pub(super) struct JoineryEdit {
    id: ElementId,
    node: FrameNode,
    sel: Option<Vec<usize>>,
    mode: Mode,
    inside: bool,
    /// The whole opening's width and height, as typed here, m.
    w: f64,
    h: f64,
    /// How it ends at the top.
    head: Option<headshape::Head>,
    /// A size being typed on its dimension in the drawing, and the text
    /// typed so far; applied on Enter or the tick, not before.
    typing: Option<(Target, String)>,
    /// A door leading outside (an entrance door): its glass may be
    /// insulating glazing with Ug; an inner door's is single glass.
    outside: bool,
    /// A door put together from leaves, lights and glazing: what the
    /// layout section shows and builds the division from.
    layout: DoorLayout,
    /// The leaf, frame and fire rating a ready variant set, made the
    /// door's on Done.
    spec: Option<DoorSpec>,
    /// The fields' sizes typed by hand, oldest first: the part of a
    /// split (its path) and its length, m. Typing another field leaves
    /// these as they are, the untyped ones beside it taking the change
    /// (George 2026-12-18); forgotten once the division is redrawn.
    typed: Vec<(Vec<usize>, f64)>,
    /// The division's shape the typed sizes belong to.
    typed_shape: String,
}

/// What a dimension in the editor's drawing measures, to be typed on.
#[derive(Clone, Debug, PartialEq)]
enum Target {
    /// The field at the path: its width (`true`) or height.
    Field(Vec<usize>, bool),
    /// The whole opening's width (`true`) or height.
    Whole(bool),
}

/// The split above `path` that sets the field's width (`across`) or
/// height: the nearest one running that way, with the child of it the
/// field is in.
fn sizing_split(node: &FrameNode, path: &[usize], across: bool) -> Option<Vec<usize>> {
    for n in (1..=path.len()).rev() {
        if let Some(FrameNode::Split { across: a, .. }) = node.at(&path[..n - 1]) {
            if *a == across {
                return Some(path[..n].to_vec());
            }
        }
    }
    None
}

/// The division's shape without its sizes: which fields there are.
fn shape(node: &FrameNode) -> String {
    match node {
        FrameNode::Leaf(_) => "L".into(),
        FrameNode::Split { across, parts, .. } => format!(
            "{}({})",
            if *across { "v" } else { "h" },
            parts.iter().map(shape).collect::<Vec<_>>().join(",")
        ),
    }
}

/// How long the part `child` of a split is along `across`: the span of
/// its fields as laid out.
fn part_length(fields: &[Field], child: &[usize], across: bool) -> Option<f64> {
    let mut span: Option<(f64, f64)> = None;
    for f in fields.iter().filter(|f| f.path.starts_with(child)) {
        let (a, b) = if across { (f.x0, f.x1) } else { (f.y0, f.y1) };
        span = Some(match span {
            Some((lo, hi)) => (lo.min(a), hi.max(b)),
            None => (a, b),
        });
    }
    span.map(|(a, b)| b - a)
}

/// Make the part `child` of its split, now `len` long, `target` long.
/// The parts of the split typed before (`kept`) keep their size, the
/// others beside it take the rest; where every other one was typed, the
/// one typed longest ago gives way. The whole opening stays as it is.
/// The indices of the parts that gave way, or None where it cannot be
/// so long.
fn set_part(
    node: &mut FrameNode,
    child: &[usize],
    len: f64,
    target: f64,
    kept: &[usize],
) -> Option<Vec<usize>> {
    let (i, parent) = child.split_last()?;
    let Some(FrameNode::Split { sizes, parts, .. }) = node.at_mut(parent) else {
        return None;
    };
    let n = parts.len();
    if *i >= n || n < 2 {
        return None;
    }
    sizes.resize(n, 1.0);
    let sum: f64 = sizes.iter().sum::<f64>().max(1e-9);
    let part: Vec<f64> = sizes.iter().map(|v| v / sum).collect();
    // the room the split shares out, without its bars
    let room = len / part[*i].max(1e-9);
    let mut free: Vec<usize> = (0..n).filter(|j| j != i && !kept.contains(j)).collect();
    if free.is_empty() {
        free = kept.iter().copied().filter(|j| j != i).take(1).collect();
    }
    let held: f64 = (0..n)
        .filter(|j| j != i && !free.contains(j))
        .map(|j| part[j])
        .sum();
    let rest = 1.0 - target / room - held;
    // every field giving way at least 100 mm
    if target < 0.1 || rest * room < 0.1 * free.len() as f64 - 1e-9 {
        return None;
    }
    let had: f64 = free.iter().map(|j| part[*j]).sum();
    for j in 0..n {
        sizes[j] = if j == *i {
            target / room
        } else if free.contains(&j) {
            if had > 1e-9 {
                part[j] / had * rest
            } else {
                rest / free.len() as f64
            }
        } else {
            part[j]
        };
    }
    Some(free)
}

/// How the fields are laid out: a door or not, the whole opening's
/// width and height and the frame's width, m.
type Lay = (bool, f64, f64, f64);

impl JoineryEdit {
    /// Size the part `child` of a split to `target` along `across` as
    /// typed by hand, the ones typed before staying as typed.
    fn type_part(&mut self, lay: Lay, child: &[usize], across: bool, target: f64) -> bool {
        let now = shape(&self.node);
        if now != self.typed_shape {
            self.typed.clear();
            self.typed_shape = now;
        }
        let (door, w, h, fw) = lay;
        let (fields, _) = self.node.layout_of(door, w, h, fw);
        let Some(len) = part_length(&fields, child, across) else {
            return false;
        };
        let Some((_, parent)) = child.split_last() else {
            return false;
        };
        // the split's parts typed before, oldest first
        let kept: Vec<usize> = self
            .typed
            .iter()
            .filter(|(p, _)| p.len() == child.len() && p[..p.len() - 1] == *parent && p != child)
            .filter_map(|(p, _)| p.last().copied())
            .collect();
        let Some(gave) = set_part(&mut self.node, child, len, target, &kept) else {
            return false;
        };
        // what gave way is no longer as typed; this one is, newest
        self.typed.retain(|(p, _)| {
            p != child
                && !(p.len() == child.len()
                    && p[..p.len() - 1] == *parent
                    && gave.contains(p.last().unwrap_or(&usize::MAX)))
        });
        self.typed.push((child.to_vec(), target));
        true
    }

    /// The whole opening resized: the fields typed by hand keep their
    /// sizes, the others take the change.
    fn keep_typed(&mut self, lay: Lay) {
        if shape(&self.node) != self.typed_shape {
            self.typed.clear();
            return;
        }
        let typed = std::mem::take(&mut self.typed);
        for (child, len) in typed {
            let across = child
                .split_last()
                .and_then(|(_, parent)| match self.node.at(parent) {
                    Some(FrameNode::Split { across, .. }) => Some(*across),
                    _ => None,
                });
            if let Some(across) = across {
                let _ = self.type_part(lay, &child, across, len);
            }
        }
    }
}

/// A typed length in mm ("1 470", "1470,5") in metres.
fn typed_mm(text: &str) -> Option<f64> {
    let t: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    let t = t.trim_end_matches("mm");
    t.parse::<f64>()
        .ok()
        .filter(|v| *v > 0.0)
        .map(|v| v / 1000.0)
}

/// What the opening being edited is, read once a frame.
struct Subject {
    name: String,
    door: bool,
    w: f64,
    h: f64,
    fw: f64,
    /// A door's frame allowance: what its opening is wider and higher
    /// than its leaf.
    allow: Option<(f64, f64)>,
    /// A fire door: its glass is fire-resistant glass.
    fire: bool,
    /// The frame a door's layout is built in, at each jamb.
    build_fw: f64,
    /// Its outline, when its head is not level.
    shape: Option<Vec<glam::DVec2>>,
}

/// The frame a door's leaf is reckoned with: its own, or a lining.
fn door_frame(o: &creabim_core::Opening) -> creabim_core::joinery::DoorFrame {
    o.door
        .as_ref()
        .map_or(creabim_core::joinery::DoorFrame::Lining, |d| d.frame)
}

/// A door's frame at each jamb (and head) as its division is laid out,
/// and what its opening is wider and higher than its single leaf: the
/// frame's allowance, or both jambs as typed (Šírka rámu).
fn door_frame_of(spec: Option<&DoorSpec>, o: &creabim_core::Opening) -> (f64, (f64, f64)) {
    let frame = spec.map_or_else(|| door_frame(o), |d| d.frame);
    let (aw, ah) = frame.allowance();
    match spec.and_then(|d| d.jamb) {
        Some(j) if j.is_finite() && j > 0.0 => (j, (2.0 * j, ah)),
        _ => (aw / 2.0, (aw, ah)),
    }
}

impl CreaBimApp {
    /// Open the editor on the door or window `id`.
    pub(super) fn joinery_open(&mut self, id: ElementId) {
        let Some(ElementKind::Opening(o)) = self.doc.model().get(id).map(|e| &e.kind) else {
            return;
        };
        if o.kind == OpeningKind::Hole {
            return;
        }
        if o.is_garage() {
            self.status = crate::i18n::tr(
                "A garage door has no fields to divide: its panels and wicket door are set in Properties.",
            );
            return;
        }
        let model = self.doc.model();
        // a door with a room on one side only, else one in an outer wall
        let outside = o.kind == OpeningKind::Door
            && creabim_geom::joinerylist::leads_outside(model, id).unwrap_or_else(|| {
                model.levels().any(|(l, _)| {
                    creabim_geom::sitefoot::outer_walls(model, l.id).contains(&o.host)
                })
            });
        let node = if o.kind == OpeningKind::Door {
            // a door's turning leaves are its door leaves
            division_of(o).as_door()
        } else {
            division_of(o)
        };
        let (fw, allow) = door_frame_of(o.door.as_ref(), o);
        let layout = DoorLayout::read(&node, o.width, o.height, fw, allow);
        self.joinery = Some(JoineryEdit {
            id,
            node,
            sel: None,
            mode: Mode::Select,
            inside: false,
            w: o.width,
            h: o.height,
            head: o.head,
            typing: None,
            outside,
            layout,
            spec: None,
            typed: vec![],
            typed_shape: String::new(),
        });
    }

    /// `joinery:edit` from a tab: the editor on the selected door or
    /// window.
    pub(super) fn joinery_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "joinery" || arg != "edit" {
            return false;
        }
        let picked = self.selection.all().into_iter().find(|id| {
            matches!(
                self.doc.model().get(*id).map(|e| &e.kind),
                Some(ElementKind::Opening(o)) if o.is_joinery()
            )
        });
        match picked {
            Some(id) => self.joinery_open(id),
            None => {
                self.status =
                    crate::i18n::tr("Select a window or a door first, then open its editor.")
            }
        }
        true
    }

    /// The editor's window, while it is open.
    pub(super) fn joinery_window(&mut self, ctx: &egui::Context) {
        let Some(mut ed) = self.joinery.take() else {
            return;
        };
        let subject = match self.doc.model().get(ed.id) {
            Some(e) => match &e.kind {
                ElementKind::Opening(o) => {
                    let door = o.kind == OpeningKind::Door;
                    // a door's frame as it will be once done: its leaf the
                    // opening less the frame's allowance
                    let spec = ed.spec.as_ref().or(o.door.as_ref());
                    let fw = match (spec, door) {
                        (Some(_), true) => door_frame_of(spec, o).0,
                        _ => o.frame.fitted(ed.w, ed.h, 1.0).width,
                    };
                    Subject {
                        // its mark as the plans show it, else its name in
                        // the interface's language
                        name: creabim_core::marks::mark_of(self.doc.model(), e.id)
                            .unwrap_or_else(|| crate::i18n::tr(&e.name)),
                        door,
                        w: ed.w,
                        h: ed.h,
                        fw,
                        allow: door.then(|| door_frame_of(spec, o).1),
                        fire: spec.is_some_and(|d| d.fire.is_some()),
                        build_fw: door_frame_of(spec, o).0,
                        shape: creabim_core::Opening {
                            width: ed.w,
                            height: ed.h,
                            head: ed.head,
                            ..o.clone()
                        }
                        .profile()
                        .map(|p| p.outline()),
                    }
                }
                _ => return,
            },
            None => return,
        };
        // the others of its kind that have a division, to take one over
        let others: Vec<(String, FrameNode)> = self
            .doc
            .model()
            .iter()
            .filter(|e| e.id != ed.id)
            .filter_map(|e| match &e.kind {
                ElementKind::Opening(o)
                    if (o.kind == OpeningKind::Door) == subject.door && o.division.is_some() =>
                {
                    Some((e.name.clone(), o.division.clone()?))
                }
                _ => None,
            })
            .collect();
        let t = crate::i18n::tr;
        let mut open = true;
        let (mut done, mut cancel) = (false, false);
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        let typing = ed.typing.is_some();
        let title = format!(
            "{} {}",
            t(if subject.door {
                "Door editor"
            } else {
                "Window editor"
            }),
            subject.name
        );
        super::shell::window(title)
            .id(egui::Id::new("joinery.edit"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(470.0, 350.0))
            .default_size(crate::app::shell::at_least(Vec2::new(940.0, 700.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (m, text, hint) in [
                        (
                            Mode::Select,
                            "Select",
                            "Click a field to set how it opens, what fills it and how large it is.",
                        ),
                        (
                            Mode::Mullion,
                            "Mullion",
                            "Click in a field to split it by an upright where you click.",
                        ),
                        (
                            Mode::Transom,
                            "Transom",
                            "Click in a field to split it by a cross member where you click.",
                        ),
                    ] {
                        ui.selectable_value(&mut ed.mode, m, t(text))
                            .on_hover_text(t(hint));
                    }
                    ui.separator();
                    ui.selectable_value(&mut ed.inside, false, t("From outside"));
                    ui.selectable_value(&mut ed.inside, true, t("From inside"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(t("Done")).clicked() {
                            done = true;
                        }
                        if ui.button(t("Cancel")).clicked() {
                            cancel = true;
                        }
                    });
                });
                ui.separator();
                ui.horizontal_top(|ui| {
                    draw(ui, &mut ed, &subject);
                    ui.separator();
                    // all of it reachable by scrolling (George 2026-12-15)
                    egui::ScrollArea::vertical()
                        .id_salt("joinery.side")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(330.0);
                                side(ui, &mut ed, &subject, &others);
                            });
                        });
                });
            });
        // Esc ends typing on a dimension first, the editor only after
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            cancel = true;
        }
        if done {
            self.joinery_commit(&ed, subject.door);
        } else if open && !cancel {
            self.joinery = Some(ed);
        }
    }

    fn joinery_commit(&mut self, ed: &JoineryEdit, door: bool) {
        let Some(before) = self.doc.model().get(ed.id).cloned() else {
            return;
        };
        let mut after = before.clone();
        if let ElementKind::Opening(o) = &mut after.kind {
            // a division that says nothing is left out
            let plain = match &ed.node {
                FrameNode::Leaf(s) => {
                    !s.panel
                        && s.glazing.is_none()
                        && s.glass.is_none()
                        && if door {
                            s.op == LeafOp::DoorLeft
                        } else {
                            s.op == LeafOp::Fixed
                                && o.frame.panes_across <= 1
                                && o.frame.panes_up <= 1
                        }
                }
                _ => false,
            };
            o.division = if plain { None } else { Some(ed.node.clone()) };
            // a ready variant's leaf, frame and fire rating
            if let Some(spec) = &ed.spec {
                let mut d = spec.clone();
                if let Some(old) = &o.door {
                    d.slide = old.slide;
                    if old.frame == d.frame {
                        d.jamb = old.jamb;
                    }
                }
                o.door = Some(d);
            }
            o.head = ed.head;
            // the whole size typed here; a door's leaf keeps its frame's
            // allowance
            let (dw, dh) = (ed.w - o.width, ed.h - o.height);
            if dw.abs() > 1e-6 || dh.abs() > 1e-6 || (door && ed.spec.is_some()) {
                if door {
                    // a door is its leaf: the opening follows from it
                    let frame = door_frame(o);
                    let (aw, ah) = door_frame_of(o.door.as_ref(), o).1;
                    let mut d = o.door.clone().unwrap_or_else(|| {
                        creabim_core::joinery::DoorSpec::fitting(frame, o.width, o.height)
                    });
                    d.nom_width = (ed.w - aw).max(0.3);
                    d.nom_height = (ed.h - ah).max(1.0);
                    let slides = d.slide.is_some();
                    creabim_core::joinery::apply_door(o, d);
                    // the opening stays as typed, whatever the frame (a
                    // sliding door's is its passage's)
                    if !slides {
                        o.width = ed.w;
                        o.height = ed.h;
                    }
                } else {
                    o.width = ed.w;
                    o.height = ed.h;
                }
            }
        }
        if after == before {
            return;
        }
        let label = if door {
            "Door division"
        } else {
            "Window division"
        };
        match self
            .doc
            .commit(Transaction::new(label).replace(before, after))
        {
            Ok(_) => self.status = crate::i18n::tr(label),
            Err(e) => self.status = format!("Couldn't do that: {e}"),
        }
    }
}

/// The ops a field of a window or of a door can have.
/// The ways a field can open: a door's leaves are door leaves (no
/// turning or tilting sashes), fixed or sliding parts beside them.
fn ops(door: bool) -> Vec<LeafOp> {
    LeafOp::ALL
        .into_iter()
        .filter(|o| {
            if door {
                *o == o.in_door() && !o.tilts() && *o != LeafOp::TopHung
            } else {
                !o.is_door()
            }
        })
        .collect()
}

fn mm(v: f64) -> String {
    format!("{:.0}", v * 1000.0)
}

/// The drawing: the frame, its bars and fields with their symbols and
/// sizes; a click picks or splits.
fn draw(ui: &mut egui::Ui, ed: &mut JoineryEdit, s: &Subject) {
    let pad = 56.0_f32;
    // room on the left for both rows of heights with their numbers
    let pad_x = 88.0_f32;
    let room = 500.0_f32;
    let k = (room / s.w as f32).min(room / s.h as f32);
    let size = Vec2::new(s.w as f32 * k + pad_x + pad, s.h as f32 * k + 2.0 * pad);
    let (resp, painter) = ui.allocate_painter(size, egui::Sense::click());
    let o = resp.rect.min;
    let inside = ed.inside;
    let px = |x: f64| o.x + pad_x + (if inside { s.w - x } else { x }) as f32 * k;
    let py = |y: f64| o.y + pad + (s.h - y) as f32 * k;
    let rect = |x0: f64, y0: f64, x1: f64, y1: f64| {
        Rect::from_two_pos(Pos2::new(px(x0), py(y0)), Pos2::new(px(x1), py(y1)))
    };
    let vis = ui.visuals();
    let ink = vis.text_color();
    let dark = vis.dark_mode;
    let frame_fill = if dark {
        Color32::from_gray(205)
    } else {
        Color32::from_gray(235)
    };
    let line = Stroke::new(1.0, Color32::from_gray(if dark { 40 } else { 70 }));
    let glass = Color32::from_rgb(168, 205, 228);
    let frosted = Color32::from_rgb(222, 230, 236);
    let panel = Color32::from_gray(150);
    let leaf = Color32::from_rgb(170, 128, 88);
    let accent = vis.selection.stroke.color;
    // a rectangle of the drawing, cut to the outline it lies in: the
    // opening's with a shaped head, or the inside of its frame
    let part = |within: &Option<Vec<glam::DVec2>>, r: [f64; 4], fill: Color32, line: Stroke| {
        match within {
            None => {
                let r = rect(r[0], r[2], r[1], r[3]);
                painter.rect_filled(r, 0.0, fill);
                painter.rect_stroke(r, 0.0, line, egui::StrokeKind::Inside);
            }
            Some(c) => {
                let c = headshape::clipped(c, r[0], r[1], r[2], r[3]);
                if c.len() > 2 {
                    let c = c.iter().map(|q| Pos2::new(px(q.x), py(q.y))).collect();
                    painter.add(egui::Shape::convex_polygon(c, fill, line));
                }
            }
        }
    };
    let clear = Color32::TRANSPARENT;
    let inner = (s.shape.as_ref()).map(|c| headshape::inset(c, s.fw, s.door));
    part(&s.shape, [0.0, s.w, 0.0, s.h], frame_fill, line);
    let (fields, bars) = ed.node.layout_of(s.door, s.w, s.h, s.fw);
    for b in &bars {
        part(&inner, [b.x0, b.x1, b.y0, b.y1], clear, line);
    }
    let sash = |f: &Field| {
        if f.sash.op == LeafOp::Fixed {
            0.0
        } else if f.sash.op.is_door() {
            0.004
        } else {
            (s.fw * 0.75)
                .min((f.x1 - f.x0) / 4.0)
                .min((f.y1 - f.y0) / 4.0)
        }
    };
    for f in &fields {
        let sw = sash(f);
        // a door is one material: its lights' frames and panels are
        // drawn like its leaves (George 2026-12-16)
        let fill = if f.sash.op.is_door() || (s.door && f.sash.panel) {
            leaf
        } else if f.sash.panel {
            panel
        } else {
            glass
        };
        if sw > 0.0 && !f.sash.op.is_door() {
            part(&inner, [f.x0, f.x1, f.y0, f.y1], clear, line);
        }
        // matt glass drawn milky, clear glass blue
        let glass_of = |g: Option<creabim_core::joinery::Glass>| {
            if g.is_some_and(|g| !g.kind.clear()) {
                frosted
            } else {
                glass
            }
        };
        let fill = if fill == glass {
            glass_of(f.sash.glass)
        } else {
            fill
        };
        // the inside of its sash
        let within = inner
            .as_ref()
            .map(|c| headshape::inset(&headshape::clipped(c, f.x0, f.x1, f.y0, f.y1), sw, false));
        part(
            &within,
            [f.x0 + sw, f.x1 - sw, f.y0 + sw, f.y1 - sw],
            fill,
            line,
        );
        // the panes set into a leaf or a panel
        for p in f
            .sash
            .glazing
            .filter(|_| f.sash.op.is_door() || f.sash.panel)
            .map(|g| g.panes(f.x0 + sw, f.x1 - sw, f.y0 + sw, f.y1 - sw))
            .unwrap_or_default()
        {
            part(&within, p, glass_of(f.sash.glass), line);
        }
        // how it opens, dashed (George: as on paper)
        let sym = Stroke::new(1.2, Color32::from_gray(30));
        for l in sash_symbol(f, sw) {
            let (a, b) = (glam::DVec2::new(l[0], l[1]), glam::DVec2::new(l[2], l[3]));
            let cut = match &within {
                None => Some((a, b)),
                Some(c) => headshape::cut_line(c, a, b),
            };
            let Some((a, b)) = cut else { continue };
            painter.extend(egui::Shape::dashed_line(
                &[Pos2::new(px(a.x), py(a.y)), Pos2::new(px(b.x), py(b.y))],
                sym,
                7.0,
                4.0,
            ));
        }
        if ed.sel.as_deref() == Some(f.path.as_slice()) {
            part(
                &inner,
                [f.x0, f.x1, f.y0, f.y1],
                clear,
                Stroke::new(2.5, accent),
            );
        }
    }
    // sizes: the fields along the bottom and the left, and the whole
    let font = egui::FontId::proportional(11.0);
    let dim = Stroke::new(1.0, ink.gamma_multiply(0.7));
    // each number's place, to be clicked and typed on
    let mut spots: Vec<(Rect, Target, f64)> = vec![];
    let dim_h = |a: f64, b: f64, y: f32, text: String| {
        let (xa, xb) = (px(a), px(b));
        painter.line_segment([Pos2::new(xa, y), Pos2::new(xb, y)], dim);
        for x in [xa, xb] {
            painter.line_segment([Pos2::new(x, y - 4.0), Pos2::new(x, y + 4.0)], dim);
        }
        painter.text(
            Pos2::new((xa + xb) / 2.0, y - 2.0),
            egui::Align2::CENTER_BOTTOM,
            text,
            font.clone(),
            ink,
        );
    };
    let dim_v = |a: f64, b: f64, x: f32, text: String| {
        let (ya, yb) = (py(a), py(b));
        painter.line_segment([Pos2::new(x, ya), Pos2::new(x, yb)], dim);
        for y in [ya, yb] {
            painter.line_segment([Pos2::new(x - 4.0, y), Pos2::new(x + 4.0, y)], dim);
        }
        painter.text(
            Pos2::new(x - 3.0, (ya + yb) / 2.0),
            egui::Align2::RIGHT_CENTER,
            text,
            font.clone(),
            ink,
        );
    };
    let bottom = fields.iter().map(|f| f.y0).fold(f64::MAX, f64::min);
    let left = fields.iter().map(|f| f.x0).fold(f64::MAX, f64::min);
    let x_left = px(if inside { s.w } else { 0.0 });
    let spot_h = |a: f64, b: f64, y: f32| {
        Rect::from_center_size(
            Pos2::new((px(a) + px(b)) / 2.0, y - 9.0),
            Vec2::new(60.0, 16.0),
        )
    };
    let spot_v = |a: f64, b: f64, x: f32| {
        Rect::from_center_size(
            Pos2::new(x - 24.0, (py(a) + py(b)) / 2.0),
            Vec2::new(48.0, 16.0),
        )
    };
    for f in &fields {
        if (f.y0 - bottom).abs() < 1e-6 && fields.len() > 1 {
            let y = py(0.0) + 16.0;
            if sizing_split(&ed.node, &f.path, true).is_some() {
                spots.push((
                    spot_h(f.x0, f.x1, y),
                    Target::Field(f.path.clone(), true),
                    f.x1 - f.x0,
                ));
            }
            dim_h(f.x0, f.x1, y, mm(f.x1 - f.x0));
        }
        if (f.x0 - left).abs() < 1e-6 && fields.len() > 1 {
            let x = x_left - 12.0;
            if sizing_split(&ed.node, &f.path, false).is_some() {
                spots.push((
                    spot_v(f.y0, f.y1, x),
                    Target::Field(f.path.clone(), false),
                    f.y1 - f.y0,
                ));
            }
            dim_v(f.y0, f.y1, x, mm(f.y1 - f.y0));
        }
    }
    dim_h(0.0, s.w, py(0.0) + 38.0, mm(s.w));
    dim_v(0.0, s.h, x_left - 50.0, mm(s.h));
    spots.push((spot_h(0.0, s.w, py(0.0) + 38.0), Target::Whole(true), s.w));
    spots.push((spot_v(0.0, s.h, x_left - 50.0), Target::Whole(false), s.h));
    typing_on(ui, ed, s, &spots);
    painter.text(
        Pos2::new(o.x + pad_x, o.y + 8.0),
        egui::Align2::LEFT_TOP,
        crate::i18n::tr(if inside {
            "Seen from inside. A triangle's point is at the hinges."
        } else {
            "Seen from outside. A triangle's point is at the hinges."
        }),
        font.clone(),
        ink.gamma_multiply(0.7),
    );
    if !resp.clicked() {
        return;
    }
    let Some(p) = resp.interact_pointer_pos() else {
        return;
    };
    let x = {
        let v = ((p.x - o.x - pad_x) / k) as f64;
        if inside {
            s.w - v
        } else {
            v
        }
    };
    let y = s.h - ((p.y - o.y - pad) / k) as f64;
    let hit = fields
        .iter()
        .find(|f| x >= f.x0 && x <= f.x1 && y >= f.y0 && y <= f.y1);
    match (hit, ed.mode) {
        (None, _) => ed.sel = None,
        (Some(f), Mode::Select) => ed.sel = Some(f.path.clone()),
        (Some(f), Mode::Mullion) => {
            ed.node
                .split(&f.path, true, (x - f.x0) / (f.x1 - f.x0).max(1e-6));
            ed.sel = None;
        }
        (Some(f), Mode::Transom) => {
            ed.node
                .split(&f.path, false, (f.y1 - y) / (f.y1 - f.y0).max(1e-6));
            ed.sel = None;
        }
    }
}

/// The numbers of the drawing typed on: a click on one opens a box over
/// it with a tick; Enter or the tick sets the size and only then is it
/// redrawn, Esc leaves it as it was.
fn typing_on(ui: &mut egui::Ui, ed: &mut JoineryEdit, s: &Subject, spots: &[(Rect, Target, f64)]) {
    let t = crate::i18n::tr;
    for (i, (r, target, now)) in spots.iter().enumerate() {
        let id = egui::Id::new(("joinery.dim", i));
        let editing = ed.typing.as_ref().is_some_and(|(x, _)| x == target);
        if !editing {
            let hit = ui
                .interact(*r, id, egui::Sense::click())
                .on_hover_text(t("Click to type the size, then Enter or ✔"));
            if hit.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
            }
            if hit.clicked() {
                ed.typing = Some((target.clone(), format!("{:.0}", now * 1000.0)));
            }
            continue;
        }
        let Some((_, text)) = ed.typing.as_mut() else {
            continue;
        };
        let field = Rect::from_min_size(
            r.min - Vec2::new(4.0, 2.0),
            Vec2::new(r.width() + 8.0, 20.0),
        );
        // a child of its own, so the box over the drawing does not move
        // the panel beside the drawing (George 2026-12-18)
        let mut over = ui.new_child(egui::UiBuilder::new().max_rect(field.union(
            Rect::from_min_size(field.right_top(), Vec2::new(26.0, 20.0)),
        )));
        let edit = over.put(
            field,
            egui::TextEdit::singleline(text)
                .id(id.with("text"))
                .horizontal_align(egui::Align::Center),
        );
        if !edit.has_focus() && !edit.lost_focus() {
            edit.request_focus();
        }
        let tick = over.put(
            Rect::from_min_size(
                field.right_top() + Vec2::new(3.0, 0.0),
                Vec2::new(22.0, 20.0),
            ),
            egui::Button::new("✔"),
        );
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ed.typing = None;
            return;
        }
        if !(enter || tick.clicked()) {
            continue;
        }
        let Some(v) = typed_mm(text) else {
            ed.typing = None;
            return;
        };
        match target {
            Target::Whole(true) => {
                ed.w = v.clamp(0.3, 12.0);
                ed.keep_typed((s.door, ed.w, ed.h, s.fw));
            }
            Target::Whole(false) => {
                ed.h = v.clamp(0.3, 6.0);
                ed.keep_typed((s.door, ed.w, ed.h, s.fw));
            }
            Target::Field(path, across) => {
                if let Some(child) = sizing_split(&ed.node, path, *across) {
                    let _ = ed.type_part((s.door, ed.w, ed.h, s.fw), &child, *across, v);
                }
            }
        }
        let _ = now;
        ed.typing = None;
        return;
    }
}

/// The side panel: the field picked, and the whole division.
fn side(ui: &mut egui::Ui, ed: &mut JoineryEdit, s: &Subject, others: &[(String, FrameNode)]) {
    let t = crate::i18n::tr;
    let (fields, _) = ed.node.layout_of(s.door, s.w, s.h, s.fw);
    ui.label(
        egui::RichText::new(format!(
            "{} × {} mm · {} {}",
            mm(s.w),
            mm(s.h),
            fields.len(),
            t(if fields.len() == 1 { "field" } else { "fields" })
        ))
        .weak(),
    );
    ui.add_space(6.0);
    // a door is typed by its leaf, the opening following from the
    // frame; a window by its whole opening, in millimetres
    // a door divided into leaves and fixed parts: its whole opening
    let divided = matches!(ed.node, FrameNode::Split { .. });
    let (aw, ah) = if divided {
        (0.0, 0.0)
    } else {
        s.allow.unwrap_or((0.0, 0.0))
    };
    ui.label(
        egui::RichText::new(t(if s.door && !divided {
            "Door leaf"
        } else {
            "The whole opening"
        }))
        .strong(),
    );
    let mut resized = false;
    for (label, v, a, lo, hi) in [
        ("Width", &mut ed.w, aw, 0.3, 12.0),
        ("Height", &mut ed.h, ah, 0.3, 6.0),
    ] {
        ui.horizontal(|ui| {
            ui.label(t(label));
            let mut mm = ((*v - a) * 1000.0).round();
            if ui
                .add(
                    // typed numbers apply on Enter or on leaving the field
                    egui::DragValue::new(&mut mm)
                        .speed(10.0)
                        .range(lo * 1000.0..=hi * 1000.0)
                        .max_decimals(0)
                        .update_while_editing(false)
                        .suffix(" mm"),
                )
                .changed()
            {
                *v = mm / 1000.0 + a;
                resized = true;
            }
        });
    }
    if resized {
        // the fields typed by hand keep their sizes
        ed.keep_typed((s.door, ed.w, ed.h, s.fw));
    }
    super::wallsui::head_fields(ui, &mut ed.head, s.door, s.w, s.h);
    if s.door && !divided {
        ui.label(
            egui::RichText::new(format!(
                "{}: {} × {} mm",
                t("Structural opening"),
                mm(ed.w),
                mm(ed.h)
            ))
            .weak(),
        );
    }
    if s.door {
        ui.add_space(8.0);
        door_layout_ui(ui, ed, s);
    }
    ui.add_space(8.0);
    let sel = ed.sel.clone();
    let picked = sel
        .as_ref()
        .and_then(|p| fields.iter().find(|f| &f.path == p).cloned());
    match (sel, picked) {
        (Some(path), Some(f)) => {
            ui.label(egui::RichText::new(t("The field picked")).strong());
            let Sash {
                mut op,
                mut panel,
                mut glazing,
                mut glass,
            } = f.sash;
            let mut changed = false;
            egui::ComboBox::from_id_salt("joinery.op")
                .selected_text(t(op.label()))
                .width(230.0)
                .show_ui(ui, |ui| {
                    for x in ops(s.door) {
                        changed |= ui.selectable_value(&mut op, x, t(x.label())).changed();
                    }
                });
            if !op.is_door() {
                changed |= ui
                    .checkbox(&mut panel, t("A solid panel instead of glass"))
                    .changed();
            }
            // glass set into a door leaf or a panel: none, whole, or a
            // pane given from each edge (George 2026-11-22)
            if op.is_door() || panel {
                changed |= glazing_ui(ui, &mut glazing, f.x1 - f.x0, f.y1 - f.y0);
            } else {
                glazing = None;
            }
            // the glass of what the field holds (George 2026-12-16)
            let holds_glass = Sash {
                op,
                panel,
                glazing,
                glass,
            }
            .has_glass();
            let mut same_for_all = false;
            if holds_glass {
                let mut g = glass.unwrap_or_else(|| default_glass(s, ed.outside));
                if glass_ui(ui, &mut g, s, ed.outside, "joinery.field.glass") {
                    glass = Some(g);
                    changed = true;
                }
                same_for_all = ui
                    .button(t("The same glass in every field"))
                    .on_hover_text(t("Give every glazed field of it this glass."))
                    .clicked();
                if same_for_all {
                    glass = Some(g);
                }
            } else {
                glass = None;
            }
            if changed || same_for_all {
                if let Some(n) = ed.node.at_mut(&path) {
                    *n = FrameNode::Leaf(Sash {
                        op,
                        panel,
                        glazing,
                        glass,
                    });
                }
            }
            if same_for_all {
                set_glass_everywhere(&mut ed.node, glass);
                ed.layout.glass = glass.unwrap_or_default();
            }
            ui.label(format!(
                "{} {} × {} mm",
                t("Clear size"),
                mm(f.x1 - f.x0),
                mm(f.y1 - f.y0)
            ));
            // its size along its parent's split
            if let Some((i, parent)) = path.split_last() {
                if let Some(FrameNode::Split { across, sizes, .. }) = ed.node.at(parent) {
                    let across = *across;
                    let sum: f64 = sizes.iter().sum();
                    let share = sizes.get(*i).copied().unwrap_or(1.0) / sum.max(1e-9);
                    let len = if across { f.x1 - f.x0 } else { f.y1 - f.y0 };
                    // only a leaf's own length is its share of the room
                    let free = len / share.max(1e-9);
                    let mut v = (len * 1000.0).round();
                    ui.horizontal(|ui| {
                        ui.label(t(if across {
                            "Field width"
                        } else {
                            "Field height"
                        }));
                        if ui
                            .add(
                                // typed whole: applied on Enter or on leaving
                                // the field, the fields beside it take the rest
                                egui::DragValue::new(&mut v)
                                    .speed(5.0)
                                    .range(100.0..=(free * 1000.0 - 100.0).round())
                                    .max_decimals(0)
                                    .update_while_editing(false)
                                    .suffix(" mm"),
                            )
                            .changed()
                        {
                            let _ =
                                ed.type_part((s.door, ed.w, ed.h, s.fw), &path, across, v / 1000.0);
                        }
                    });
                }
            }
            ui.horizontal(|ui| {
                if ui.button(t("Split by a mullion")).clicked() {
                    ed.node.split(&path, true, 0.5);
                    ed.sel = None;
                }
                if ui.button(t("Split by a transom")).clicked() {
                    ed.node.split(&path, false, 0.5);
                    ed.sel = None;
                }
            });
            if !path.is_empty()
                && ui
                    .button(t("Remove the field"))
                    .on_hover_text(t("Its room goes to the field beside it."))
                    .clicked()
            {
                ed.node.remove(&path);
                ed.sel = None;
            }
        }
        _ => {
            ui.label(
                egui::RichText::new(t("Click a field to set how it opens, what fills it and how large it is. With Mullion or Transom, click in a field where it is to be split."))
                    .weak(),
            );
        }
    }
    ui.add_space(10.0);
    ui.separator();
    if !others.is_empty() {
        ui.label(egui::RichText::new(t("Take the division over")).strong());
        egui::ComboBox::from_id_salt("joinery.copy")
            .selected_text(t("From…"))
            .width(230.0)
            .show_ui(ui, |ui| {
                for (name, node) in others {
                    if ui.selectable_label(false, name).clicked() {
                        ed.node = node.clone();
                        ed.sel = None;
                    }
                }
            });
    }
    if ui.button(t("Clear the division")).clicked() {
        ed.node = FrameNode::leaf(if s.door {
            LeafOp::DoorLeft
        } else {
            LeafOp::TiltTurnLeft
        });
        ed.sel = None;
    }
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(format!(
            "{}: {}",
            t("In schedules"),
            ed.node
                .leaves()
                .iter()
                .map(|x| x.op.code())
                .collect::<Vec<_>>()
                .join(" + ")
        ))
        .weak(),
    );
}

/// Every glazed field of `node` given `glass`.
fn set_glass_everywhere(node: &mut FrameNode, glass: Option<Glass>) {
    match node {
        FrameNode::Leaf(s) => {
            if s.has_glass() {
                s.glass = glass;
            }
        }
        FrameNode::Split { parts, .. } => {
            for p in parts {
                set_glass_everywhere(p, glass);
            }
        }
    }
}

/// The glass a field starts with: a fire door's fire-resistant glass,
/// an entrance door's insulating triple glazing, else clear single glass.
fn default_glass(s: &Subject, outside: bool) -> Glass {
    Glass {
        kind: if s.fire {
            GlassKind::FireResistant
        } else {
            GlassKind::Clear
        },
        build: if s.door && outside && !s.fire {
            GlassBuild::Triple
        } else if s.door {
            GlassBuild::Single
        } else {
            GlassBuild::Triple
        },
        ..Glass::default()
    }
}

/// The glass of a field or of a door's layout: its look, its panes (an
/// inner door's is always single glass), safety glass and an outer
/// door's or window's Ug as its maker gives it.
fn glass_ui(ui: &mut egui::Ui, g: &mut Glass, s: &Subject, outside: bool, salt: &str) -> bool {
    let t = crate::i18n::tr;
    let mut changed = false;
    // an inner door: single glass only (George 2026-12-16)
    let single_only = s.door && !outside;
    if single_only && (g.build != GlassBuild::Single || g.ug_centi.is_some()) {
        *g = g.single();
        changed = true;
    }
    egui::Grid::new(salt).num_columns(2).show(ui, |ui| {
        ui.label(t("Glass"));
        egui::ComboBox::from_id_salt((salt, "kind"))
            .selected_text(t(g.kind.label()))
            .width(170.0)
            .show_ui(ui, |ui| {
                for k in GlassKind::ALL {
                    changed |= ui.selectable_value(&mut g.kind, k, t(k.label())).changed();
                }
            });
        ui.end_row();
        ui.label(t("Glazing unit"));
        ui.add_enabled_ui(!single_only, |ui| {
            egui::ComboBox::from_id_salt((salt, "build"))
                .selected_text(t(g.build.label()))
                .width(170.0)
                .show_ui(ui, |ui| {
                    for b in GlassBuild::ALL {
                        changed |= ui.selectable_value(&mut g.build, b, t(b.label())).changed();
                    }
                })
                .response
                .on_disabled_hover_text(t("An inner door has single glass."));
        });
        ui.end_row();
        ui.label(t("Safety glass"));
        egui::ComboBox::from_id_salt((salt, "safety"))
            .selected_text(t(g.safety.label()))
            .width(170.0)
            .show_ui(ui, |ui| {
                for x in GlassSafety::ALL {
                    changed |= ui
                        .selectable_value(&mut g.safety, x, t(x.label()))
                        .changed();
                }
            });
        ui.end_row();
        if g.build.insulating() {
            ui.label("Ug");
            ui.horizontal(|ui| {
                let mut typed = g.ug_centi.is_some();
                if ui
                    .checkbox(&mut typed, "")
                    .on_hover_text(t("Ug of the glazing as its maker's data sheet gives it."))
                    .changed()
                {
                    g.set_ug(typed.then_some(0.5));
                    changed = true;
                }
                if let Some(mut u) = g.ug() {
                    if ui
                        .add(
                            egui::DragValue::new(&mut u)
                                .range(0.1..=6.0)
                                .speed(0.01)
                                .max_decimals(2)
                                .update_while_editing(false)
                                .suffix(" W/(m²K)"),
                        )
                        .changed()
                    {
                        g.set_ug(Some(u));
                        changed = true;
                    }
                } else {
                    ui.label(egui::RichText::new(t("not given")).weak());
                }
            });
            ui.end_row();
        }
    });
    if s.fire && g.kind != GlassKind::FireResistant {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            t("A fire door's glazing must be fire-resistant glass of the door's class."),
        );
    }
    changed
}

/// The door put together: a ready variant, its leaves, side and top
/// lights, how its leaves are glazed and its glass (George 2026-12-16).
/// A change builds the division and the opening anew.
fn door_layout_ui(ui: &mut egui::Ui, ed: &mut JoineryEdit, s: &Subject) {
    let t = crate::i18n::tr;
    let mut l = ed.layout.clone();
    let mut changed = false;
    egui::CollapsingHeader::new(egui::RichText::new(t("Door layout")).strong())
        .id_salt("joinery.door.layout")
        .default_open(true)
        .show(ui, |ui| {
            // ready variants, by group
            egui::ComboBox::from_id_salt("joinery.door.preset")
                .selected_text(t("Ready variants…"))
                .width(230.0)
                .show_ui(ui, |ui| {
                    let mut group = "";
                    for p in creabim_core::joinery::door_presets() {
                        if p.group != group {
                            group = p.group;
                            ui.label(egui::RichText::new(t(group)).strong());
                        }
                        if ui.selectable_label(false, t(p.name)).clicked() {
                            let keep = l.leaves.clone();
                            let mut nl = p.layout.clone();
                            // a single leaf keeps the width it has
                            if nl.leaves.len() == 1 && keep.len() == 1 {
                                nl.leaves = keep;
                            }
                            nl.hinge_left = l.hinge_left;
                            if !ed.outside && p.fire.is_none() {
                                nl.glass = nl.glass.single();
                            }
                            l = nl;
                            let mut d = DoorSpec::fitting(p.frame, s.w, s.h);
                            d.leaf = p.leaf;
                            d.fire = p.fire.map(|r| creabim_core::joinery::FireDoor {
                                rating: r.to_string(),
                                self_closing: true,
                                smoke_tight: false,
                            });
                            ed.spec = Some(d);
                            changed = true;
                        }
                    }
                });
            if let Some(d) = &ed.spec {
                ui.label(
                    egui::RichText::new(format!(
                        "{}, {}{}",
                        t(d.leaf.label()),
                        t(d.frame.label()).to_lowercase(),
                        d.fire
                            .as_ref()
                            .map(|f| format!(", {}", f.label()))
                            .unwrap_or_default()
                    ))
                    .weak(),
                );
            }
            let mm_drag = |ui: &mut egui::Ui, v: &mut f64, lo: f64, hi: f64| -> bool {
                let mut x = (*v * 1000.0).round();
                let r = ui
                    .add(
                        egui::DragValue::new(&mut x)
                            .range(lo..=hi)
                            .speed(10.0)
                            .max_decimals(0)
                            .update_while_editing(false)
                            .suffix(" mm"),
                    )
                    .changed();
                if r {
                    *v = x / 1000.0;
                }
                r
            };
            egui::Grid::new("joinery.door.layout.grid")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label(t("Leaves"));
                    ui.horizontal(|ui| {
                        let mut two = l.leaves.len() > 1;
                        changed |= ui.selectable_value(&mut two, false, t("one")).changed();
                        changed |= ui.selectable_value(&mut two, true, t("two")).changed();
                        if two && l.leaves.len() < 2 {
                            l.leaves = creabim_core::joinery::DOUBLE_LEAVES[0].to_vec();
                        } else if !two && l.leaves.len() > 1 {
                            l.leaves.truncate(1);
                        }
                    });
                    ui.end_row();
                    for i in 0..l.leaves.len() {
                        ui.label(if l.leaves.len() > 1 {
                            format!("{} {}", t("Leaf width"), i + 1)
                        } else {
                            t("Leaf width")
                        });
                        ui.horizontal(|ui| {
                            changed |= mm_drag(ui, &mut l.leaves[i], 200.0, 3000.0);
                            egui::ComboBox::from_id_salt(("joinery.leaf.w", i))
                                .selected_text("")
                                .width(18.0)
                                .show_ui(ui, |ui| {
                                    for w in creabim_core::joinery::NOMINAL_WIDTHS {
                                        if ui
                                            .selectable_label(
                                                (l.leaves[i] - w).abs() < 1e-6,
                                                format!("{:.0}", w * 1000.0),
                                            )
                                            .clicked()
                                        {
                                            l.leaves[i] = w;
                                            changed = true;
                                        }
                                    }
                                });
                        });
                        ui.end_row();
                    }
                    ui.label(t("Leaf height"));
                    ui.horizontal(|ui| {
                        changed |= mm_drag(ui, &mut l.leaf_height, 1000.0, 4000.0);
                        egui::ComboBox::from_id_salt("joinery.leaf.h")
                            .selected_text("")
                            .width(18.0)
                            .show_ui(ui, |ui| {
                                for h in creabim_core::joinery::NOMINAL_HEIGHTS {
                                    if ui
                                        .selectable_label(
                                            (l.leaf_height - h).abs() < 1e-6,
                                            format!("{:.0}", h * 1000.0),
                                        )
                                        .clicked()
                                    {
                                        l.leaf_height = h;
                                        changed = true;
                                    }
                                }
                            });
                    });
                    ui.end_row();
                    if l.leaves.len() == 1 {
                        ui.label(t("Hinges"));
                        ui.horizontal(|ui| {
                            changed |= ui
                                .selectable_value(&mut l.hinge_left, true, t("left"))
                                .changed();
                            changed |= ui
                                .selectable_value(&mut l.hinge_left, false, t("right"))
                                .changed();
                        });
                        ui.end_row();
                    }
                    ui.label(t("Side lights"));
                    egui::ComboBox::from_id_salt("joinery.door.side")
                        .selected_text(t(l.side.label()))
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            for x in SideLights::ALL {
                                changed |= ui.selectable_value(&mut l.side, x, t(x.label())).changed();
                            }
                        });
                    ui.end_row();
                    if l.side != SideLights::None {
                        ui.label(t("Side light width"));
                        changed |= mm_drag(ui, &mut l.side_width, 300.0, 3000.0);
                        ui.end_row();
                    }
                    ui.label(t("Top light"));
                    changed |= ui.checkbox(&mut l.top, "").changed();
                    ui.end_row();
                    if l.top {
                        ui.label(t("Top light height"));
                        changed |= mm_drag(ui, &mut l.top_height, 100.0, 3000.0);
                        ui.end_row();
                        ui.label(t("Top light framed"));
                        changed |= ui.checkbox(&mut l.top_frame, "").changed();
                        ui.end_row();
                    }
                    if l.side != SideLights::None || (l.top && l.top_frame) {
                        ui.label(t("Light frame"))
                            .on_hover_text(t("The solid frame round the light's glass, at least 100 mm"));
                        changed |= mm_drag(ui, &mut l.light_frame, 100.0, 500.0);
                        ui.end_row();
                    }
                    ui.label(t("Leaf glazing"));
                    let label = |g: Option<GlazingLayout>| match g {
                        None => t("No glazing"),
                        Some(x) => t(x.label()),
                    };
                    egui::ComboBox::from_id_salt("joinery.door.glazing")
                        .selected_text(label(l.glazing))
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            let mut pick = l.glazing;
                            ui.selectable_value(&mut pick, None, label(None));
                            for g in GlazingLayout::ALL {
                                ui.selectable_value(&mut pick, Some(g), label(Some(g)));
                            }
                            if pick != l.glazing {
                                l.glazing = pick;
                                changed = true;
                            }
                        });
                    ui.end_row();
                    if matches!(
                        l.glazing,
                        Some(GlazingLayout::Pane | GlazingLayout::Stacked)
                    ) {
                        ui.label(t("Glazed share of the leaf"));
                        ui.horizontal(|ui| {
                            for (n, d) in [(1, 3), (2, 3), (3, 4)] {
                                changed |= ui
                                    .selectable_value(&mut l.share, (n, d), format!("{n}/{d}"))
                                    .changed();
                            }
                        });
                        ui.end_row();
                    }
                });
            let glazed = l.glazing.is_some() || l.side != SideLights::None || l.top;
            if glazed {
                changed |= glass_ui(ui, &mut l.glass, s, ed.outside, "joinery.door.glass");
            }
            ui.label(
                egui::RichText::new(t(
                    "Each change lays the door out anew; the panes' sizes are then set field by field.",
                ))
                .weak()
                .small(),
            );
        });
    if changed {
        let allow = s.allow.unwrap_or((0.0, 0.0));
        let (node, w, h) = l.build(s.build_fw, allow);
        ed.node = node;
        ed.w = w.clamp(0.3, 12.0);
        ed.h = h.clamp(0.3, 6.0);
        ed.sel = None;
        ed.layout = l;
    }
}

/// The glazing of a door leaf or a panel `w` × `h` (m): none, or one of
/// the layouts after the makers' ranges, each sized by the mm typed:
/// the panes' edges from the leaf's, how many panes and the rails or
/// stiles between them.
fn glazing_ui(
    ui: &mut egui::Ui,
    g: &mut Option<creabim_core::joinery::Glazing>,
    w: f64,
    h: f64,
) -> bool {
    use creabim_core::joinery::Glazing;
    let t = crate::i18n::tr;
    let now = g.map(|x| x.layout());
    let label = |k: Option<GlazingLayout>| match k {
        None => t("No glazing"),
        Some(x) => t(x.label()),
    };
    let mut pick = now;
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(t("Glazing"));
        egui::ComboBox::from_id_salt("joinery.glazing")
            .selected_text(label(now))
            .width(190.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut pick, None, label(None));
                for k in GlazingLayout::ALL {
                    ui.selectable_value(&mut pick, Some(k), label(Some(k)));
                }
            });
    });
    if pick != now {
        *g = pick.map(|k| Glazing::starting(k, w, h));
        changed = true;
    }
    if let Some(x) = g.as_mut().filter(|x| !x.is_full()) {
        egui::Grid::new("joinery.glazing.insets")
            .num_columns(4)
            .show(ui, |ui| {
                for (i, (name, v)) in [
                    (t("From the left"), &mut x.left),
                    (t("From the right"), &mut x.right),
                    (t("From the top"), &mut x.top),
                    (t("From the bottom"), &mut x.bottom),
                ]
                .into_iter()
                .enumerate()
                {
                    ui.label(name);
                    changed |= ui
                        .add(
                            egui::DragValue::new(v)
                                .range(0..=3000)
                                .suffix(" mm")
                                .update_while_editing(false),
                        )
                        .changed();
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
                match x.layout() {
                    GlazingLayout::Stacked => {
                        ui.label(t("Panes"));
                        changed |= ui
                            .add(egui::DragValue::new(&mut x.rows).range(2..=8))
                            .changed();
                    }
                    GlazingLayout::Strips => {
                        ui.label(t("Strips"));
                        changed |= ui
                            .add(egui::DragValue::new(&mut x.cols).range(1..=6))
                            .changed();
                    }
                    _ => {}
                }
                if x.rows > 1 || x.cols > 1 {
                    ui.label(t("Between panes"));
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut x.gap)
                                .range(10..=1000)
                                .suffix(" mm")
                                .update_while_editing(false),
                        )
                        .changed();
                }
                ui.end_row();
            });
        // a strip that grew to several keeps its stiles between them
        if x.strips && x.cols > 1 && x.gap == 0 {
            x.gap = 100;
        }
    }
    changed
}

#[cfg(test)]
mod typing_tests {
    use super::*;

    fn ed(code: &str) -> JoineryEdit {
        JoineryEdit {
            id: ElementId::default(),
            node: FrameNode::parse(code).unwrap(),
            sel: None,
            mode: Mode::Select,
            inside: false,
            w: 3.2,
            h: 2.4,
            head: None,
            typing: None,
            outside: false,
            layout: DoorLayout::default(),
            spec: None,
            typed: vec![],
            typed_shape: String::new(),
        }
    }

    fn widths(e: &JoineryEdit, lay: Lay) -> Vec<f64> {
        let (fields, _) = e.node.layout_of(lay.0, lay.1, lay.2, lay.3);
        fields.iter().map(|f| f.x1 - f.x0).collect()
    }

    #[test]
    fn a_field_typed_on_its_dimension_gets_that_width_exactly() {
        let mut e = ed("v(1:OS-L,1:FIX)");
        let lay = (false, 1.75, 1.5, 0.07);
        assert!(e.type_part(lay, &[0], true, 1.2));
        assert!((widths(&e, lay)[0] - 1.2).abs() < 1e-9);
        // a field can't leave the one beside it nothing
        assert!(!e.type_part(lay, &[0], true, 1.8));
        // no split runs up and down here: its height is the window's
        assert!(sizing_split(&e.node, &[0], false).is_none());
    }

    #[test]
    fn fields_typed_before_keep_their_widths() {
        // George 2026-12-18: O-08, 3200 wide, three fields
        let mut e = ed("v(1:OS-L,1:FIX,1:FIX)");
        let lay = (false, 3.2, 2.4, 0.07);
        let total: f64 = widths(&e, lay).iter().sum();
        assert!(e.type_part(lay, &[0], true, 1.2));
        assert!(e.type_part(lay, &[1], true, 0.9));
        let w = widths(&e, lay);
        assert!((w[0] - 1.2).abs() < 1e-9, "{w:?}");
        assert!((w[1] - 0.9).abs() < 1e-9, "{w:?}");
        // the whole stays as typed, the untyped field takes the rest
        assert!((w.iter().sum::<f64>() - total).abs() < 1e-9);
        // every other one typed: the one typed longest ago gives way
        assert!(e.type_part(lay, &[2], true, 1.0));
        let w = widths(&e, lay);
        assert!(
            (w[1] - 0.9).abs() < 1e-9 && (w[2] - 1.0).abs() < 1e-9,
            "{w:?}"
        );
        assert!((w.iter().sum::<f64>() - total).abs() < 1e-9);
    }

    #[test]
    fn a_wider_opening_keeps_the_typed_fields() {
        let mut e = ed("v(1:OS-L,1:FIX,1:FIX)");
        let lay = (false, 3.2, 2.4, 0.07);
        assert!(e.type_part(lay, &[0], true, 1.0));
        assert!(e.type_part(lay, &[2], true, 0.8));
        e.w = 3.6;
        let lay = (false, 3.6, 2.4, 0.07);
        e.keep_typed(lay);
        let w = widths(&e, lay);
        assert!(
            (w[0] - 1.0).abs() < 1e-9 && (w[2] - 0.8).abs() < 1e-9,
            "{w:?}"
        );
    }

    #[test]
    fn typed_sizes_read_with_spaces_and_commas() {
        assert_eq!(typed_mm("1 470"), Some(1.47));
        assert_eq!(typed_mm("1470,5 mm"), Some(1.4705));
        assert_eq!(typed_mm("14x"), None);
        assert_eq!(typed_mm(""), None);
    }
}
