//! The Mass tool as a quick building in 3D (George 2026-12-29): the shape
//! set in the bar, the outline drawn like a slab's with the whole house
//! shown under the pointer, and its numbers in Properties
//! (`creabim_core::massform`).

use crate::ghost::{Ghost, Part};
use crate::planview::{PlanState, Tool};
use crate::slabtool::SlabMode;
use creabim_core::massform::{MassForm, MassRoof};
use creabim_core::{Element, ElementId, ElementKind, FreeMesh, Model};
use eframe::egui;
use glam::{DVec2, DVec3};

/// What the bar sets for new masses.
#[derive(Clone, Debug)]
pub struct MassSettings {
    pub form: MassForm,
    /// Its underside above the level, or above the lowest ground under it.
    pub base: f64,
    /// Standing on the terrain where there is one.
    pub on_ground: bool,
    /// A building around ours ([`FreeMesh::context`]).
    pub context: bool,
    /// One of those on our plot, counted in its built-up area
    /// ([`FreeMesh::existing`]); else a neighbour's.
    pub on_plot: bool,
}

impl Default for MassSettings {
    fn default() -> Self {
        Self {
            form: MassForm::default(),
            base: 0.0,
            on_ground: true,
            context: true,
            on_plot: false,
        }
    }
}

impl MassSettings {
    /// The mass over `outline` on `level`.
    pub fn mass(&self, model: &Model, level: ElementId, outline: &[DVec2]) -> Option<FreeMesh> {
        let z = model.level(level).map_or(0.0, |l| l.elevation);
        let ground = self
            .on_ground
            .then(|| {
                outline
                    .iter()
                    .filter_map(|p| creabim_core::chimneycheck::terrain_at(model, *p))
                    .reduce(f64::min)
            })
            .flatten()
            .map_or(0.0, |g| g - z);
        let mut m = self.form.mass(Some(level), outline, ground + self.base)?;
        m.context = self.context;
        m.existing = self
            .context
            .then(|| creabim_core::site::Existing::new(!self.on_plot));
        Some(m)
    }

    pub fn element(&self, model: &Model, level: ElementId, outline: &[DVec2]) -> Option<Element> {
        let name = if self.context && self.on_plot {
            "Existing building on the plot"
        } else if self.context {
            "Neighbouring building"
        } else {
            "Mass"
        };
        self.mass(model, level, outline)
            .map(|m| Element::new(name, ElementKind::FreeMesh(m)))
    }
}

/// The tool taken in hand: a façade and a depth draw a house standing any
/// way round, so that is how it starts.
pub fn taken(state: &mut PlanState) {
    if matches!(
        state.slab_mode,
        SlabMode::Polygon | SlabMode::FillRoom | SlabMode::FromSketch
    ) {
        state.slab_mode = SlabMode::Turned;
    }
}

/// The interface icon of a mass's roof.
fn icon(r: MassRoof) -> &'static str {
    match r {
        MassRoof::Flat => "roof-flat",
        MassRoof::Shed => "roof-mono",
        MassRoof::Gable => "roof-gable",
        MassRoof::Hip => "roof-hip",
        MassRoof::HalfHip => "roof-half-hip",
        MassRoof::Pyramid => "roof-pyramid",
        MassRoof::Mansard => "roof-mansard",
        MassRoof::Arch => "roof-arch",
    }
}

pub fn tool_options(state: &PlanState) -> Vec<serde_json::Value> {
    use serde_json::json;
    let s = &state.parts.mass;
    let f = &s.form;
    let toggle = |id: &str, label: &str, on: bool, icon: &str, hint: &str| json!({"kind": "toggle", "id": format!("part:mass.{id}"), "label": label, "on": on, "icon": icon, "hint": hint});
    let num = |key: &str, label: &str, value: f64, unit: &str, step: f64, hint: &str| {
        json!({
            "kind": "number", "key": format!("part.mass_{key}"), "label": label, "value": value,
            "unit": unit, "step": step, "min": -100.0, "max": 1000.0, "hint": hint,
        })
    };
    let mut v: Vec<_> = MassRoof::ALL
        .iter()
        .map(|r| {
            toggle(
                &format!("{r:?}"),
                r.label(),
                f.roof == *r,
                icon(*r),
                "The roof of new masses",
            )
        })
        .collect();
    v.push(num(
        "wall",
        "Wall height",
        f.wall,
        "m",
        0.1,
        "The height of new masses' walls, up to where the roof starts",
    ));
    if f.roof != MassRoof::Flat {
        v.push(num(
            "pitch",
            "Pitch",
            f.pitch,
            "°",
            1.0,
            "The slope of new masses' roofs; the ridge's height can be set in Properties",
        ));
    }
    v.push(num(
        "base",
        "Base",
        s.base,
        "m",
        0.1,
        "Height of new masses' undersides above the level, or above the ground under them",
    ));
    v.push(toggle(
        "ground",
        "On the ground",
        s.on_ground,
        "terrain",
        "New masses stand on the lowest point of the terrain under them; without a terrain on the level",
    ));
    v.push(toggle(
        "context",
        "Neighbouring building",
        s.context,
        "house",
        "A building around ours: it shades and shows in 3D and in site plans, not in the other drawings nor in the quantities",
    ));
    if s.context {
        v.push(toggle(
            "onplot",
            "Stands on the plot",
            s.on_plot,
            "existing-building",
            "New buildings stand on our plot already: outlined heavy in the site plan, in its legend and counted in the built-up area; off, a neighbour's, hatched and counted nowhere",
        ));
    }
    v
}

pub fn set_option(s: &mut MassSettings, key: &str, v: f64) {
    match key {
        "wall" => s.form.wall = v.clamp(0.0, 300.0),
        "pitch" => s.form.pitch = v.clamp(0.0, 90.0),
        "base" => s.base = v.clamp(-100.0, 1000.0),
        _ => {}
    }
}

pub fn toggle_option(s: &mut MassSettings, what: &str) {
    match what {
        "ground" => s.on_ground = !s.on_ground,
        "context" => s.context = !s.context,
        "onplot" => s.on_plot = !s.on_plot,
        w => {
            if let Some(r) = MassRoof::ALL.into_iter().find(|r| format!("{r:?}") == w) {
                set_roof(&mut s.form, r);
            }
        }
    }
}

/// Another roof: the slope stays between those it reads the same for.
fn set_roof(f: &mut MassForm, r: MassRoof) {
    let same = |r: MassRoof| {
        matches!(
            r,
            MassRoof::Gable | MassRoof::Hip | MassRoof::HalfHip | MassRoof::Pyramid
        )
    };
    if r != f.roof && r != MassRoof::Flat && !(same(r) && same(f.roof) && f.pitch > 1.0) {
        f.pitch = r.start_pitch();
    }
    f.roof = r;
}

/// The building the clicks so far and the pointer make, drawn see-through.
pub fn preview(
    painter: &egui::Painter,
    project: &dyn Fn(DVec3) -> Option<egui::Pos2>,
    model: &Model,
    level: ElementId,
    state: &PlanState,
    outline: &[DVec2],
) {
    if state.tool != Tool::Mass || outline.len() < 3 {
        return;
    }
    let Some(m) = state.parts.mass.mass(model, level, outline) else {
        return;
    };
    let z = m.origin + DVec3::Z * model.level(level).map_or(0.0, |l| l.elevation);
    let mut part = Part {
        points: m.mesh.vertices.iter().map(|v| z + m.to_model(*v)).collect(),
        ..Default::default()
    };
    for (i, f) in m.mesh.faces.iter().enumerate() {
        part.tris.extend(m.mesh.face_triangles(i));
        for k in 0..f.len() {
            let (a, b) = (f[k] as usize, f[(k + 1) % f.len()] as usize);
            if a < b {
                part.edges.push((part.points[a], part.points[b]));
            }
        }
    }
    let ghost = Ghost { parts: vec![part] };
    crate::ghost::draw(painter, project, &ghost, crate::theme::interaction());
}

/// Which existing building a mass around ours is in the site plan and its
/// legend (George 2026-12-30: the old house on the plot counts in its
/// built-up area).
fn site_plan_fields(ui: &mut egui::Ui, model: &Model, m: &mut FreeMesh) -> &'static str {
    use creabim_core::site::Existing;
    let mut label = "";
    let words = |x: Option<bool>| match x {
        None => "Its shape only",
        Some(n) => Existing::new(n).label(),
    };
    let now = m.existing.as_ref().map(|x| x.neighbour);
    crate::app::helpui::combo(ui, "In the site plan")
        .selected_text(crate::i18n::tw(words(now)))
        .show_ui(ui, |ui| {
            for x in [None, Some(false), Some(true)] {
                if ui
                    .selectable_label(now == x, crate::i18n::tw(words(x)))
                    .clicked()
                    && now != x
                {
                    m.existing = x.map(Existing::new);
                    label = "Existing building's kind";
                }
            }
        });
    if let Some(x) = &mut m.existing {
        let l = crate::partstool::existing_fields(ui, x);
        if !l.is_empty() {
            label = l;
        }
    }
    if let Some(x) = m.existing() {
        crate::partstool::standing_note(ui, model, &creabim_geom::existing::mass_parts(m), x);
    }
    label
}

/// The rows of a mass in Properties: the building it is shaped as. The
/// edit's name when something changed.
pub fn fields(ui: &mut egui::Ui, model: &Model, m: &mut FreeMesh) -> &'static str {
    use crate::app::shapeui::{degrees, metres};
    let mut label = "";
    if crate::props::switch(ui, &mut m.context, "Neighbouring building")
        .on_hover_text(crate::i18n::t("A building around ours: it shades and shows in 3D and in site plans, not in the other drawings nor in the quantities"))
        .changed()
    {
        label = "Neighbouring building";
    }
    if m.context {
        let l = site_plan_fields(ui, model, m);
        if !l.is_empty() {
            label = l;
        }
    }
    if m.form.is_none() {
        return label;
    }
    if !crate::props::subsection(ui, "mass.form", "Building shape", true) {
        return label;
    }
    let Some(mut f) = m.live_form().cloned() else {
        crate::props::note(
            ui,
            crate::i18n::t("Shaped by hand: its corners and faces are its own now."),
        );
        if crate::props::action(
            ui,
            "",
            "Back to the numbers",
            "The shape its outline, heights and roof give again; what was moved by hand is lost (Ctrl+Z brings it back)",
            true,
        )
        .clicked()
        {
            if let Some(f) = m.form.as_deref().cloned() {
                if m.set_form(f) {
                    return "Mass shape";
                }
            }
        }
        return label;
    };
    let was = f.clone();
    let mut roof = f.roof;
    crate::app::helpui::combo(ui, "Roof")
        .selected_text(crate::i18n::tw(roof.label()))
        .show_ui(ui, |ui| {
            for r in MassRoof::ALL {
                ui.selectable_value(&mut roof, r, crate::i18n::tw(r.label()));
            }
        });
    if roof != f.roof {
        set_roof(&mut f, roof);
    }
    if let Some(mut size) = f.rectangle() {
        if metres(ui, "Length", &mut size.x, 0.1, 1000.0)
            | metres(ui, "Width", &mut size.y, 0.1, 1000.0)
        {
            f.set_rectangle(size);
        }
    }
    metres(ui, "Wall height", &mut f.wall, 0.0, 300.0);
    let built = f.built();
    if built != MassRoof::Flat {
        let (tip, most) = match f.roof {
            MassRoof::Mansard => ("The lower slope", 89.0),
            MassRoof::Arch => (
                "The slope where the vault starts; 90° is a half circle",
                90.0,
            ),
            _ => ("The roof's slope", 85.0),
        };
        degrees(ui, "Pitch", &mut f.pitch, 0.0, most, tip);
        if built == MassRoof::Mansard {
            metres(ui, "Lower slope's height", &mut f.lower_height, 0.05, 50.0);
            degrees(
                ui,
                "Upper pitch",
                &mut f.upper,
                1.0,
                85.0,
                "The upper slope",
            );
        }
        if built == MassRoof::HalfHip {
            let mut p = f.upright * 100.0;
            crate::props::row(ui, "Upright gable", |ui| {
                crate::props::fill(
                    ui,
                    egui::DragValue::new(&mut p)
                        .range(0.0..=100.0)
                        .speed(1.0)
                        .max_decimals(0)
                        .suffix(" %"),
                )
                .on_hover_text(crate::i18n::t(
                    "How much of the gable's height is upright under the half-hip",
                ))
            });
            f.upright = p / 100.0;
        }
        let ridge = f.ridge();
        let mut to = ridge;
        if metres(ui, "Ridge height", &mut to, 0.0, 400.0) && (to - ridge).abs() > 1e-9 {
            f.set_ridge(to.max(f.wall + 0.01));
        }
        metres(ui, "Overhang", &mut f.overhang, 0.0, 5.0);
        if f.roof.turns()
            && crate::props::action(
                ui,
                "",
                "Turn the roof",
                "The ridge along the next side (a mono-pitch roof's low side)",
                true,
            )
            .clicked()
        {
            f.turn_roof();
        }
        if built != f.roof {
            crate::props::note(
                ui,
                format!(
                    "{} {}",
                    crate::i18n::t("This roof can't lie on this outline; built instead:"),
                    crate::i18n::tr(built.label())
                ),
            );
        }
    }
    // how high it stands, as the survey and the sections give heights
    let z = m.origin.z
        + m.level
            .and_then(|l| model.level(l))
            .map_or(0.0, |l| l.elevation);
    if m.rot_x == 0.0 && m.rot_y == 0.0 {
        crate::props::note(
            ui,
            format!(
                "{} {} · {} {}",
                crate::i18n::t("Eaves"),
                crate::units::elevation(z + f.eave() * m.scale),
                crate::i18n::t("ridge"),
                crate::units::elevation(z + f.ridge() * m.scale)
            ),
        );
    }
    crate::props::note(
        ui,
        crate::i18n::t("Drag the round handles, or press Enter to edit it: every corner, edge and face then moves freely."),
    );
    if f != was && m.set_form(f) {
        label = "Mass shape";
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::Document;

    fn draw(mode: SlabMode, clicks: &[DVec2], set: impl Fn(&mut MassSettings)) -> Document {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut st = PlanState::default();
        st.tool = Tool::Mass;
        st.slab_mode = mode;
        set(&mut st.parts.mass);
        let mut sel = crate::selection::Selection::default();
        for p in clicks {
            crate::planview::plan_tool(&mut doc, level, Tool::Mass, *p, &mut st, &mut sel).unwrap();
        }
        assert!(sel.active.is_some(), "the new mass is picked");
        doc
    }

    fn mass(doc: &Document) -> FreeMesh {
        doc.model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::FreeMesh(m) if m.form.is_some() => Some(m.clone()),
                _ => None,
            })
            .next()
            .unwrap()
    }

    #[test]
    fn three_clicks_stand_a_turned_house_with_its_roof() {
        let u = DVec2::from_angle(0.4);
        let a = DVec2::new(30.0, 5.0);
        let doc = draw(
            SlabMode::Turned,
            &[a, a + u * 12.0, a + u * 12.0 + u.perp() * 8.0],
            |s| toggle_option(s, "Hip"),
        );
        let m = mass(&doc);
        let f = m.live_form().unwrap();
        assert_eq!(f.roof, MassRoof::Hip);
        let size = f.rectangle().unwrap();
        assert!(
            (size - DVec2::new(12.0, 8.0)).abs().max_element() < 1e-6,
            "{size}"
        );
        let top = 3.0 + 4.0 * 35f64.to_radians().tan();
        assert!((f.ridge() - top).abs() < 1e-6);
        assert!(m.context);
    }

    #[test]
    fn a_neighbour_is_in_no_quantity_nor_elevation_and_a_mass_of_ours_is() {
        let clicks = [DVec2::new(30.0, 5.0), DVec2::new(40.0, 13.0)];
        for ours in [false, true] {
            let doc = draw(SlabMode::Rectangle, &clicks, |s| s.context = !ours);
            let id = doc
                .model()
                .iter()
                .find(|e| matches!(&e.kind, ElementKind::FreeMesh(m) if m.form.is_some()))
                .unwrap()
                .id;
            let counted = creabim_core::takeoff::lines(doc.model())
                .iter()
                .any(|i| i.element == id && i.category == "Masses");
            assert_eq!(counted, ours);
            let mut doc = doc;
            let drawn = |m: &Model, v: ElementId| {
                creabim_geom::section::view_drawing(m, v)
                    .is_some_and(|d| d.items.iter().any(|i| i.id() == id))
            };
            let level = doc.model().levels().next().unwrap().0.id;
            let plan = Element::new("p", ElementKind::View(creabim_core::View::plan(level)));
            let mut site = creabim_core::View::plan(level);
            site.graphics.range.from_above = true;
            site.graphics.range.footprint = true;
            let site = Element::new("s", ElementKind::View(site));
            let (p, s) = (plan.id, site.id);
            doc.commit(
                creabim_core::Transaction::new("v")
                    .insert(plan)
                    .insert(site),
            )
            .unwrap();
            let m = doc.model();
            assert_eq!(drawn(m, p), ours, "plan");
            assert!(drawn(m, s), "site plan, ours {ours}");
        }
    }
}
