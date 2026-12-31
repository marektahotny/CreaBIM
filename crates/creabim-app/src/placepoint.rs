//! Setting the whole building freely on the plot by one of its points
//! (George 2026-12-23: his steel structure by a column): click the point
//! of the building, then where it goes on the map, then the way it turns.
//! The outline of the building follows the pointer with the S-JTSK
//! coordinates its point would have there. The model's building stays as
//! drawn; the ground goes under it ([`creabim_core::mapgroup`]).

use crate::i18n::tr;
use crate::planview::{PlanState, Xf};
use creabim_core::{Document, ElementId, ElementKind, Model};
use creabim_geom::plan::PlanItem;
use creabim_geom::section::Drawing;
use eframe::egui::{self, Stroke};
use glam::DVec2;

pub const ASK_POINT: &str = "In the site plan, click the building's point to set it by (a column's centre, a corner). Esc leaves it.";
const ASK_TARGET: &str = "Now click where that point goes on the map. Esc leaves it.";
const ASK_TURN: &str =
    "Now click the way the building's longer side runs (a boundary's corner or line), or press Enter to leave it unturned.";

/// What has been clicked so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlacePoint {
    /// The building's point.
    pub from: Option<DVec2>,
    /// Where it goes on the ground.
    pub to: Option<DVec2>,
}

/// The building's lines in the site plan: what goes with it.
fn building_lines(model: &Model, plan: &Drawing) -> Vec<(DVec2, DVec2)> {
    let of_building = |id: ElementId| {
        matches!(
            model.get(id).map(|e| &e.kind),
            Some(
                ElementKind::Wall(_)
                    | ElementKind::Column(_)
                    | ElementKind::Roof(_)
                    | ElementKind::FreeMesh(_)
            )
        )
    };
    let mut out = vec![];
    for it in plan.items.iter().filter(|it| of_building(it.id())) {
        match it {
            PlanItem::Line { a, b, .. } => out.push((*a, *b)),
            PlanItem::Polygon { points, .. } => {
                out.extend((0..points.len()).map(|k| (points[k], points[(k + 1) % points.len()])))
            }
            _ => {}
        }
    }
    out
}

/// The way the building runs from `from`: along the model's axis it
/// reaches furthest on.
fn runs(lines: &[(DVec2, DVec2)], from: DVec2) -> DVec2 {
    let reach = |u: DVec2| {
        lines
            .iter()
            .flat_map(|(a, b)| [*a, *b])
            .map(|p| (p - from).dot(u))
            .fold(0.0, f64::max)
    };
    let mut best = DVec2::X;
    for u in [DVec2::NEG_X, DVec2::Y, DVec2::NEG_Y] {
        if reach(u) > reach(best) + 1e-6 {
            best = u;
        }
    }
    best
}

/// How near the pointer a column's centre is taken, points on screen.
const CENTRE_REACH: f32 = 8.0;

/// The column's centre nearest by `away`, within reach.
fn column_centre(model: &Model, away: impl Fn(DVec2) -> f32) -> Option<DVec2> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Column(c) if c.piece.is_none() => Some((away(c.position), c.position)),
            _ => None,
        })
        .filter(|c| c.0 <= CENTRE_REACH)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|c| c.1)
}

/// Degrees anticlockwise that turn `u` the way of `to`.
fn turn_between(u: DVec2, to: DVec2) -> f64 {
    let d = (to.to_angle() - u.to_angle()).to_degrees();
    (d + 180.0).rem_euclid(360.0) - 180.0
}

/// One frame of the tool in a site plan. An error to say, if any.
#[allow(clippy::too_many_arguments)]
pub fn interact(
    ui: &egui::Ui,
    doc: &mut Document,
    plan: &Drawing,
    state: &mut PlanState,
    xf: &Xf,
    painter: &egui::Painter,
    response: &egui::Response,
    pointer: Option<DVec2>,
    snap: Option<crate::snaps::Snap>,
) -> Option<String> {
    let mut now = state.place_point?;
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.place_point = None;
        state.status = Some(tr("The site is left as it was."));
        return None;
    }
    // a column's centre goes before the corners of its section beside it
    // while the column is small on screen; zoomed in, its corners snap too
    let centre = match (now.from, response.hover_pos()) {
        (None, Some(at)) => column_centre(doc.model(), |p| xf.to_screen(p).distance(at)),
        _ => None,
    };
    let (pointer, snap) = match centre {
        Some(c) => (
            Some(c),
            Some(crate::snaps::Snap {
                kind: crate::snaps::SnapKind::Center,
                p: c.extend(0.0),
                host: None,
            }),
        ),
        None => (pointer, snap),
    };
    let ink = crate::theme::interaction();
    let lines = building_lines(doc.model(), plan);
    let mut degrees = 0.0;
    if let Some(at) = pointer.filter(|_| response.hovered()) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        if let Some(s) = snap {
            crate::snaps::draw(painter, s, xf.to_screen(s.p.truncate()), None);
        }
        // the building where it would stand
        if let Some(from) = now.from {
            let to = now.to.unwrap_or(at);
            if now.to.is_some() && xf.to_screen(at).distance(xf.to_screen(to)) > 8.0 {
                degrees = turn_between(runs(&lines, from), at - to);
                painter.line_segment(
                    [xf.to_screen(to), xf.to_screen(at)],
                    Stroke::new(1.0, ink.gamma_multiply(0.6)),
                );
            }
            let r = DVec2::from_angle(degrees.to_radians());
            let place = |p: DVec2| xf.to_screen(to + r.rotate(p - from));
            for (a, b) in &lines {
                painter.line_segment([place(*a), place(*b)], Stroke::new(1.5, ink));
            }
            painter.circle_stroke(xf.to_screen(to), 5.0, Stroke::new(1.5, ink));
        }
        // what the point reads: S-JTSK there, and the turn
        let mut text = creabim_core::annotation::coordinate_text(
            doc.model(),
            creabim_core::annotation::SJTSK_PATTERN,
            now.to.unwrap_or(at),
            0.0,
        );
        if now.to.is_some() {
            text += &format!("\n{}°", crate::i18n::num(degrees, 2));
        }
        let vis = ui.visuals();
        let galley =
            painter.layout_no_wrap(text, egui::FontId::proportional(13.0), vis.text_color());
        let pos = xf.to_screen(at) + egui::vec2(16.0, 16.0);
        let back = egui::Rect::from_min_size(pos, galley.size()).expand(5.0);
        painter.rect_filled(back, 4.0, vis.window_fill);
        painter.rect_stroke(back, 4.0, Stroke::new(1.0, ink), egui::StrokeKind::Outside);
        painter.galley(pos, galley, vis.text_color());
    }
    let click = pointer.filter(|_| response.clicked());
    match (now.from, now.to, click) {
        (None, _, Some(p)) => {
            now.from = Some(p);
            state.place_point = Some(now);
            state.status = Some(tr(ASK_TARGET));
        }
        (Some(_), None, Some(p)) => {
            now.to = Some(p);
            state.place_point = Some(now);
            state.status = Some(tr(ASK_TURN));
        }
        (Some(from), Some(to), click) => {
            let straight =
                ui.input(|i| i.key_pressed(egui::Key::Enter)) || response.secondary_clicked();
            if click.is_none() && !straight {
                return None;
            }
            let degrees = if straight { 0.0 } else { degrees };
            state.place_point = None;
            let (tx, r) = creabim_core::mapgroup::place_by_point(doc.model(), from, to, degrees);
            if tx.ops.is_empty() {
                state.status = Some(tr(
                    if creabim_core::mapgroup::group(doc.model()).0.is_empty() {
                        "There is no map to move: download or import the site's map first."
                    } else {
                        "The site is left as it was."
                    },
                ));
                return None;
            }
            // the site plans keep looking at the same ground
            let model = doc.model();
            let site = |v: &ElementId| {
                matches!(model.get(*v).map(|e| &e.kind),
                    Some(ElementKind::View(v)) if v.graphics.range.is_site())
            };
            let mut cameras: Vec<&mut (DVec2, f32)> = vec![];
            cameras.extend(state.cameras.iter_mut().filter(|c| site(c.0)).map(|c| c.1));
            cameras.extend(
                state
                    .area_cameras
                    .iter_mut()
                    .filter(|c| site(&c.0 .1))
                    .map(|c| c.1),
            );
            let looked: Vec<DVec2> = cameras.iter().map(|c| c.0).collect();
            for c in &mut cameras {
                c.0 = r.apply(c.0);
            }
            if let Err(e) = doc.commit(tx) {
                for (c, was) in cameras.iter_mut().zip(looked) {
                    c.0 = was;
                }
                return Some(e.to_string());
            }
            state.status = Some(tr(
                "The building stands on the plot by the point picked. The map kept its S-JTSK coordinates; the floor plans stay as drawn. Ctrl+Z to undo.",
            ));
        }
        _ => {}
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longer_side_from_a_corner_column_gives_the_way_it_turns() {
        let c = [
            DVec2::ZERO,
            DVec2::new(8.0, 0.0),
            DVec2::new(8.0, 3.5),
            DVec2::new(0.0, 3.5),
        ];
        let lines: Vec<_> = (0..4).map(|k| (c[k], c[(k + 1) % 4])).collect();
        assert_eq!(runs(&lines, c[0]), DVec2::X);
        assert_eq!(runs(&lines, c[2]), DVec2::NEG_X);
        assert!((turn_between(DVec2::NEG_X, DVec2::NEG_Y) - 90.0).abs() < 1e-9);
    }
}
