//! Properties of shapes drawn by hand (George 2026-12-21): a wall's own
//! outline and lean, a roof's own planes, a stair's drawn steps. Their
//! points are dragged by grips too.

use creabim_core::members::{Roof, Stair};
use creabim_core::stairdraw::DrawnSteps;
use creabim_core::{roofplanes, wallshape, Element, ElementId, ElementKind, Transaction, Wall};
use eframe::egui::{self, DragValue, Id};
use glam::DVec2;

pub(crate) fn metres(ui: &mut egui::Ui, label: &str, v: &mut f64, lo: f64, hi: f64) -> bool {
    crate::props::row(ui, label, |ui| {
        crate::props::fill(ui, crate::units::drag(v).range(lo..=hi)).changed()
    })
}

pub(crate) fn degrees(
    ui: &mut egui::Ui,
    label: &str,
    v: &mut f64,
    lo: f64,
    hi: f64,
    tip: &str,
) -> bool {
    crate::props::row(ui, label, |ui| {
        crate::props::fill(
            ui,
            DragValue::new(v)
                .range(lo..=hi)
                .speed(0.5)
                .max_decimals(2)
                .suffix("°"),
        )
        .on_hover_text(crate::i18n::t(tip))
        .changed()
    })
}

/// Which of `n` parts is picked in a list, kept between frames.
fn picked(
    ui: &mut egui::Ui,
    key: &'static str,
    label: &str,
    n: usize,
    name: impl Fn(usize) -> String,
) -> usize {
    let id = Id::new(key);
    let mut at = ui
        .data(|d| d.get_temp::<usize>(id))
        .unwrap_or(0)
        .min(n.saturating_sub(1));
    crate::props::Combo::new(label)
        .selected_text(name(at))
        .show_ui(ui, |ui| {
            for i in 0..n {
                if ui.selectable_label(i == at, name(i)).clicked() {
                    at = i;
                }
            }
        });
    ui.data_mut(|d| d.insert_temp(id, at));
    at
}

fn pick(ui: &mut egui::Ui, key: &'static str, i: usize) {
    ui.data_mut(|d| d.insert_temp(Id::new(key), i));
}

const WALL_POINT: &str = "wall.shape.point";
const ROOF_PLANE: &str = "roof.own.plane";
const STEP: &str = "stair.own.step";

/// A wall's own outline and lean. Returns the edit's name when something
/// changed.
pub(crate) fn wall_rows(ui: &mut egui::Ui, w: &mut Wall) -> &'static str {
    let mut label = "";
    if w.curtain.is_some() {
        return label;
    }
    let has = |w: &Wall, top: bool| {
        w.shape
            .as_ref()
            .is_some_and(|s| !(if top { &s.top } else { &s.base }).is_empty())
    };
    if !w.is_arc() {
        for (top, text, tip) in [
            (true, "Own outline of the top", "The top runs through points of its own: a gable, a slant, a broken line or steps. Drag them in a section, an elevation or 3D."),
            (false, "Own outline of the base", "The base runs through points of its own, such as steps down with the ground."),
        ] {
            let mut on = has(w, top);
            if crate::props::switch(ui, &mut on, text)
                .on_hover_text(crate::i18n::t(tip))
                .changed()
            {
                if !on {
                    if let Some(s) = &mut w.shape {
                        if top { &mut s.top } else { &mut s.base }.clear();
                    }
                } else if top {
                    wallshape::own_top(w);
                } else {
                    wallshape::own_base(w);
                }
                label = "Wall outline";
            }
        }
    }
    let points = wallshape::points(w);
    let tops = w.shape.as_ref().map_or(0, |s| s.top.len());
    if !points.is_empty() {
        let len = w.length();
        let at = picked(ui, WALL_POINT, "Outline point", points.len(), |i| {
            format!(
                "{} {}",
                crate::i18n::tr(if i < tops { "Top" } else { "Base" }),
                if i < tops { i } else { i - tops } + 1
            )
        });
        let ends = if at < tops {
            (0, tops - 1)
        } else {
            (tops, points.len() - 1)
        };
        let inner = at != ends.0 && at != ends.1;
        let mut p = points[at];
        let mut along = p.x * len;
        let moved = if inner {
            metres(ui, "Along the wall", &mut along, 0.0, len)
        } else {
            crate::props::row(ui, "Along the wall", |ui| {
                ui.label(crate::units::len(along))
            });
            false
        };
        if moved | metres(ui, "Point height", &mut p.y, -20.0, 100.0) {
            wallshape::set_point(w, at, DVec2::new(along / len.max(1e-9), p.y));
            label = "Wall outline";
        }
        let (add, gone) = crate::props::actions2(
            ui,
            "",
            ("Add a point", "In the middle after this one", at != ends.1),
            ("Remove", "Take this point out", inner),
        );
        if add {
            if let Some(i) = wallshape::insert_point(w, at) {
                pick(ui, WALL_POINT, i);
            }
            label = "Wall outline";
        }
        if gone && wallshape::remove_point(w, at) {
            pick(ui, WALL_POINT, at - 1);
            label = "Wall outline";
        }
    }
    // towards the exterior positive, whichever side that is
    let lean = w.shape.as_ref().map_or([0.0; 2], |s| s.lean);
    let [mut outer, mut inner] = if w.flip {
        [lean[0], lean[1]]
    } else {
        // not a minus nought
        [0.0 - lean[1], 0.0 - lean[0]]
    };
    let was = outer;
    let most = wallshape::MOST_LEAN;
    let whole = degrees(
        ui,
        "Lean",
        &mut outer,
        -most,
        most,
        "How far the wall leans from the plumb: outwards positive, inwards negative. Both faces lean together.",
    );
    if whole {
        inner = (inner + outer - was).clamp(-most, most);
    }
    let one = degrees(
        ui,
        "Inner face",
        &mut inner,
        -most,
        most,
        "The inner face's own angle: another than the outer one's makes the wall thinner or thicker upwards. Its core tapers, the layers keep their thickness.",
    );
    if whole || one {
        let s = w.shape.get_or_insert_with(Default::default);
        s.lean = if w.flip {
            [outer, inner]
        } else {
            [-inner, -outer]
        };
        label = "Wall lean";
    }
    if !label.is_empty() {
        wallshape::tidy(w);
    }
    label
}

/// A roof's own planes, or the way to them. Returns the edit's name when
/// something changed.
pub(crate) fn roof_rows(ui: &mut egui::Ui, r: &mut Roof) -> &'static str {
    let mut label = "";
    let mut own = r.planes.is_some();
    if crate::props::switch(ui, &mut own, "Own planes")
        .on_hover_text(crate::i18n::t("Each slope becomes a plane of its own height, pitch and outline; one can run on at another height than its neighbour. The shape and pitch of the whole roof no longer change them."))
        .changed()
    {
        if own {
            r.take_planes();
        } else {
            r.planes = None;
        }
        label = "Roof planes";
    }
    let Some(planes) = r.planes.as_mut() else {
        return label;
    };
    let n = planes.len();
    let names: Vec<String> = planes
        .iter()
        .enumerate()
        .map(|(i, f)| {
            format!(
                "{} {}: {}°",
                crate::i18n::tr("Plane"),
                i + 1,
                crate::i18n::num(roofplanes::pitch(f), 1)
            )
        })
        .collect();
    let at = picked(ui, ROOF_PLANE, "Plane", n, |i| {
        names.get(i).cloned().unwrap_or_default()
    });
    if let Some(f) = planes.get_mut(at) {
        let mut foot = roofplanes::foot(f);
        if metres(ui, "Low edge", &mut foot, -20.0, 100.0) {
            roofplanes::set_foot(f, foot);
            label = "Roof planes";
        }
        let (mut pitch, mut to) = (roofplanes::pitch(f), roofplanes::rises_to(f));
        let steeper = degrees(
            ui,
            "Pitch",
            &mut pitch,
            0.0,
            roofplanes::MOST,
            "The plane's own pitch; its lowest corner keeps its height",
        );
        let turned = degrees(
            ui,
            "Rises to",
            &mut to,
            0.0,
            360.0,
            "Which way the plane rises in plan: 0° to the right, 90° up",
        );
        if steeper || turned {
            roofplanes::set_slope(f, pitch, to);
            label = "Roof planes";
        }
    }
    let (down, across) = crate::props::actions2(
        ui,
        "Cut in two",
        (
            "Down it",
            "Two planes side by side, each then with a height and pitch of its own",
            true,
        ),
        ("Across it", "A lower and an upper plane", true),
    );
    if (down || across) && r.split_plane(at, across) {
        label = "Cut a roof plane";
    }
    let (meet, gone) = crate::props::actions2(
        ui,
        "",
        ("Join", "Moves the corners the planes share to where the planes really meet; planes that can't meet stay stepped", n > 1),
        ("Remove", "Take this plane away", n > 1),
    );
    if meet && r.meet_planes(5.0) {
        label = "Close the steps between roof planes";
    }
    if gone && r.remove_plane(at) {
        label = "Remove a roof plane";
    }
    crate::props::note(
        ui,
        "Drag a plane's middle up or down in a section, an elevation or 3D, its corners in plan.",
    );
    label
}

/// [`stair_rows`] of a stair, not of a ramp.
pub(crate) fn stair_rows_if(
    ui: &mut egui::Ui,
    model: &creabim_core::Model,
    s: &mut Stair,
) -> &'static str {
    if s.ramp.is_some() {
        return "";
    }
    let rise = s.rise(model);
    stair_rows(ui, s, rise)
}

/// A stair's drawn steps. Returns the edit's name when something changed.
pub(crate) fn stair_rows(ui: &mut egui::Ui, s: &mut Stair, rise: f64) -> &'static str {
    let mut label = "";
    let mut own = s.drawn.is_some();
    if crate::props::switch(ui, &mut own, "Own steps")
        .on_hover_text(crate::i18n::t("Every step and landing becomes an outline of its own, edited by its corners. The risers go on sharing the stair's rise equally."))
        .changed()
    {
        if own {
            s.take_steps(rise);
        } else {
            s.drawn = None;
        }
        label = "Drawn steps";
    }
    let Some(d) = s.drawn.as_mut() else {
        return label;
    };
    let n = d.treads.len();
    let names: Vec<String> = d
        .treads
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let what = crate::i18n::tr(if t.landing { "Landing" } else { "Stair step" });
            format!("{what} {}", i + 1)
        })
        .collect();
    let at = picked(ui, STEP, "Stair step", n, |i| {
        names.get(i).cloned().unwrap_or_default()
    });
    if let Some(t) = d.treads.get_mut(at) {
        if crate::props::switch(ui, &mut t.landing, "It is a landing")
            .on_hover_text(crate::i18n::t(
                "Its depth is no going, and the flights are counted from it",
            ))
            .changed()
        {
            label = "Drawn steps";
        }
    }
    let (add, gone) = crate::props::actions2(
        ui,
        "Stair steps",
        ("Add", "Two steps of this one", true),
        ("Remove", "This step and the next one become one", n > 1),
    );
    if add {
        d.split(at);
        label = "Drawn steps";
    }
    if gone && d.remove(at + 1) {
        label = "Drawn steps";
    }
    let (left, right) = crate::props::actions2(
        ui,
        "Add a corner",
        (
            "Left",
            "On the left side of this step, looking up; then drag it",
            true,
        ),
        (
            "Right",
            "On the right side of this step, looking up; then drag it",
            true,
        ),
    );
    if left || right {
        d.add_corner(at, left);
        label = "Drawn steps";
    }
    if let Some(t) = d.treads.get(at) {
        let bent = !(t.left.is_empty() && t.right.is_empty());
        if crate::props::action(
            ui,
            "",
            "Straight sides",
            "Takes the corners on this step's sides away",
            bent,
        )
        .clicked()
        {
            d.straighten(at);
            label = "Drawn steps";
        }
    }
    s.follow_steps();
    crate::props::note(ui, "Drag the steps' corners in plan or 3D.");
    label
}

/// The front edge of a step `e` is drawn as: an open sketch or a line
/// drafted in a plan, from its first point to its last, and its level.
pub(crate) fn step_line(
    model: &creabim_core::Model,
    e: &Element,
) -> Option<([DVec2; 2], Option<ElementId>)> {
    match &e.kind {
        ElementKind::Sketch(sk) if !sk.closed && sk.circle.is_none() && sk.net.is_none() => {
            let p = sk.model_points();
            let (a, b) = (p.first()?, p.last()?);
            // a line, not one that is upright
            (a.truncate().distance(b.truncate()) > 1e-6)
                .then(|| ([a.truncate(), b.truncate()], sk.level))
        }
        ElementKind::Detail(d) if matches!(d.kind, creabim_core::DetailKind::Line(_)) => {
            let ElementKind::View(v) = &model.get(d.view)?.kind else {
                return None;
            };
            let creabim_core::ViewKind::Plan { level, .. } = v.kind else {
                return None;
            };
            let frame = creabim_core::DrawingFrame::of(model, d.view)?;
            let on = |p: &DVec2| frame.to_model(*p).truncate();
            Some(([on(d.points.first()?), on(d.points.last()?)], Some(level)))
        }
        _ => None,
    }
}

impl super::CreaBimApp {
    /// Are lines picked that a stair can be made of?
    pub(crate) fn step_lines_picked(&self) -> bool {
        let model = self.doc.model();
        let is_line = |id: &ElementId| {
            model
                .get(*id)
                .is_some_and(|e| step_line(model, e).is_some())
        };
        self.selection.all().iter().filter(|id| is_line(id)).count() > 1
    }

    /// A stair whose nosings are the lines picked, which it takes the
    /// place of.
    pub(crate) fn stair_from_lines(&mut self) {
        let model = self.doc.model();
        let mut lines: Vec<[DVec2; 2]> = vec![];
        let mut taken: Vec<Element> = vec![];
        let mut level: Option<ElementId> = None;
        for id in self.selection.all() {
            let Some(e) = model.get(id) else { continue };
            let Some((line, on)) = step_line(model, e) else {
                continue;
            };
            level = level.or(on);
            lines.push(line);
            taken.push(e.clone());
        }
        let level = level.or_else(|| self.work_level().map(|l| l.0));
        let (Some(mut d), Some(level)) = (DrawnSteps::from_lines(&lines), level) else {
            self.status = crate::i18n::tr(
                "Select the lines of the steps' front edges first: at least two lines.",
            );
            return;
        };
        let (a, b) = (d.nosings[0], d.nosings[1]);
        let start = (a[0] + a[1]) / 2.0;
        let up = (b[0] + b[1]) / 2.0 - start;
        let mut s = Stair::new(level, start, up.to_angle().to_degrees().rem_euclid(360.0));
        for p in d.nosings.iter_mut().flatten() {
            *p = s.step_to_local(*p);
        }
        s.drawn = Some(Box::new(d));
        s.follow_steps();
        let e = Element::new(crate::i18n::tr("Stair"), ElementKind::Stair(s));
        let id = e.id;
        let mut tx = Transaction::new("Stair from drawn steps");
        for t in taken {
            tx.ops.push(creabim_core::Op::Remove(t));
        }
        let r = self.doc.commit(tx.insert(e));
        let ok = r.is_ok();
        self.report(
            r,
            "A stair of the drawn steps. Its landings are marked in Properties, step by step.",
        );
        if ok {
            self.selection.only(id);
        }
    }
}
