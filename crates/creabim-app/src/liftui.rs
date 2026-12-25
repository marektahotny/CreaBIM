//! The Elevator tool (výťah, George 2026-12-22): a click sets the middle of
//! its shaft. The bar picks its kind, the sides its doors are on, its shaft
//! and its turn; the Properties hold all of it: the car, the doors, every
//! stop with doors of its own, half-landings, the pit and the machine room.
//! What it offers is after Lapin BIM's elevator tool (MIT License,
//! Copyright (c) 2026 Ciuntuc BIM Studio S.R.L.).

use crate::planview::PlanState;
use creabim_core::lift::{Lift, LiftDrive, LiftShaft, LiftSide, LiftTube, MachineRoom, KINDS};
use creabim_core::liftcheck::Rules;
use creabim_core::{Document, Element, ElementId, ElementKind, Model, Transaction};
use eframe::egui;
use glam::DVec2;

/// The ways the doors of a new lift lie: the bar's list.
const WAYS: [(&str, &[LiftSide]); 5] = [
    ("Doors in front", &[LiftSide::Front]),
    (
        "Doors in front and behind",
        &[LiftSide::Front, LiftSide::Back],
    ),
    (
        "Doors in front and on the left",
        &[LiftSide::Front, LiftSide::Left],
    ),
    (
        "Doors in front and on the right",
        &[LiftSide::Front, LiftSide::Right],
    ),
    (
        "Doors on three sides",
        &[LiftSide::Front, LiftSide::Back, LiftSide::Right],
    ),
];

/// What the Elevator tool sets next.
#[derive(Clone, Copy, Debug, Default)]
pub struct LiftDraft {
    /// Its kind, of [`KINDS`].
    pub kind: usize,
    /// Its doors, of [`WAYS`].
    pub doors: usize,
    pub shaft: LiftShaft,
    /// Degrees anticlockwise.
    pub rotation: f64,
}

impl LiftDraft {
    /// What Lapin's list starts with is a small one; a house for several
    /// families has this one.
    pub fn new() -> Self {
        LiftDraft {
            kind: 2,
            ..Default::default()
        }
    }

    pub fn turn(&mut self) {
        self.rotation = (self.rotation + 90.0).rem_euclid(360.0);
    }

    fn pick(&mut self, kind: usize) {
        self.kind = kind;
        let k = &KINDS[kind];
        if k.through && self.doors == 0 {
            self.doors = 1;
        }
        if self.shaft != LiftShaft::Drawn {
            self.shaft = if k.glass {
                LiftShaft::Glass
            } else {
                LiftShaft::Walls
            };
        }
    }

    fn make(&self, model: &Model, level: ElementId, p: DVec2) -> Lift {
        let mut l = Lift::new(level, p, &KINDS[self.kind.min(KINDS.len() - 1)]);
        l.rotation = self.rotation;
        l.doors = WAYS[self.doors.min(WAYS.len() - 1)].1.to_vec();
        if l.doors.contains(&l.counterweight) {
            l.counterweight = LiftSide::Right;
        }
        set_shaft(&mut l, self.shaft);
        l.top_level = highest(model, level);
        l
    }
}

/// The shaft changes with a wall that suits it.
fn set_shaft(l: &mut Lift, to: LiftShaft) {
    if l.shaft == to {
        return;
    }
    l.shaft = to;
    l.thickness = match (to, l.drive) {
        (LiftShaft::Glass, _) => 0.05,
        (_, LiftDrive::Home) => 0.15,
        _ => 0.2,
    };
}

/// The highest storey over `level` with walls on it; else none, and the
/// lift goes to the next one.
fn highest(model: &Model, level: ElementId) -> Option<ElementId> {
    let z = |l: ElementId| model.level(l).map_or(f64::NEG_INFINITY, |l| l.elevation);
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) if z(w.level) > z(level) + 1e-6 => Some(w.level),
            _ => None,
        })
        .max_by(|a, b| z(*a).total_cmp(&z(*b)))
}

/// A click of the Elevator tool.
pub fn click(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), creabim_core::ModelError> {
    let l = state.members.lift.make(doc.model(), level, p);
    let stops = l.stops_in(doc.model()).len();
    state.status = Some(match l.problems(doc.model()).first() {
        Some(why) => (*why).to_string(),
        None => format!(
            "Elevator added with {stops} stops. The Properties set the doors of each stop and add half-landings."
        ),
    });
    let e = Element::new("Elevator", ElementKind::Lift(Box::new(l)));
    selection.only(e.id);
    doc.commit(Transaction::new("Place elevator").insert(e))
}

/// The tool's bar.
pub fn tool_options(d: &LiftDraft) -> Vec<serde_json::Value> {
    use serde_json::json;
    vec![
        json!({
            "kind": "menu", "key": "lift.kind", "label": "Elevator",
            "value": KINDS[d.kind.min(KINDS.len() - 1)].label,
            "hint": "What moves it, its load and the car it starts with; everything can be changed in the Properties",
        }),
        json!({
            "kind": "menu", "key": "lift.doors", "label": "Doors",
            "value": WAYS[d.doors.min(WAYS.len() - 1)].0,
            "hint": "The sides its doors are on; each stop can have its own in the Properties",
        }),
        json!({
            "kind": "menu", "key": "lift.shaft", "label": "Shaft",
            "value": d.shaft.label(),
            "hint": "With walls of its own, of glass, or standing between walls you have drawn",
        }),
        json!({
            "kind": "number", "key": "member.lift_rotation", "label": "Turn", "value": d.rotation,
            "unit": "°", "step": 15.0, "min": -360.0, "max": 360.0,
            "hint": "At 0 its front is down the plan",
        }),
        json!({
            "kind": "toggle", "id": "member:lift.turn", "label": "Turn 90°", "on": false,
            "icon": "rotate-cw", "action": true, "hint": "Turn the next elevator a quarter (also the Space key)",
        }),
    ]
}

/// The bar's drop-down lists: (action, text, ticked).
pub fn menu_items(d: &LiftDraft, key: &str) -> Option<Vec<(String, String, bool)>> {
    let list = |names: Vec<&str>, on: usize| {
        names
            .into_iter()
            .enumerate()
            .map(|(i, n)| (format!("{key}:{i}"), n.to_string(), i == on))
            .collect()
    };
    Some(match key {
        "lift.kind" => list(KINDS.iter().map(|k| k.label).collect(), d.kind),
        "lift.doors" => list(WAYS.iter().map(|w| w.0).collect(), d.doors),
        "lift.shaft" => list(
            LiftShaft::ALL.iter().map(|s| s.label()).collect(),
            LiftShaft::ALL.iter().position(|s| *s == d.shaft)?,
        ),
        _ => return None,
    })
}

/// A pick from the bar's lists; false when it isn't the tool's.
pub fn action(d: &mut LiftDraft, head: &str, arg: &str) -> bool {
    if !matches!(head, "lift.kind" | "lift.doors" | "lift.shaft") {
        return false;
    }
    let Ok(i) = arg.parse::<usize>() else {
        return true;
    };
    match head {
        "lift.kind" if i < KINDS.len() => d.pick(i),
        "lift.doors" if i < WAYS.len() => d.doors = i,
        "lift.shaft" => d.shaft = LiftShaft::ALL.get(i).copied().unwrap_or(d.shaft),
        _ => {}
    }
    true
}

/// A drop-down of named values; true when another was picked.
fn pick<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    text: &str,
    v: &mut T,
    all: &[T],
    name: impl Fn(T) -> &'static str,
) -> bool {
    let was = *v;
    let t = crate::i18n::tr;
    crate::props::Combo::new(text)
        .selected_text(t(name(*v)))
        .show_ui(ui, |ui| {
            for x in all {
                ui.selectable_value(v, *x, t(name(*x)));
            }
        });
    *v != was
}

fn size(ui: &mut egui::Ui, text: &str, v: &mut f64, lo: f64, hi: f64) -> bool {
    crate::props::row(ui, text, |ui| {
        crate::props::fill(ui, crate::units::drag(v).range(lo..=hi)).changed()
    })
}

/// A size worked out until it is typed.
fn own_size(
    ui: &mut egui::Ui,
    text: &str,
    own: &mut Option<f64>,
    now: f64,
    (lo, hi): (f64, f64),
) -> bool {
    let mut v = now;
    let changed = crate::props::row(ui, text, |ui| {
        crate::props::fill(ui, crate::units::drag(&mut v).range(lo..=hi))
            .on_hover_text(crate::i18n::tr(GUIDE))
            .changed()
    });
    if changed {
        *own = Some(v);
    }
    changed
}

const GUIDE: &str =
    "Worked out from the drive and the car, for guidance; type the size from the maker's data sheet.";

fn plain(
    ui: &mut egui::Ui,
    text: &str,
    v: &mut f64,
    (lo, hi, step): (f64, f64, f64),
    unit: &str,
) -> bool {
    crate::props::row(ui, text, |ui| {
        crate::props::fill(
            ui,
            egui::DragValue::new(v)
                .range(lo..=hi)
                .speed(step)
                .max_decimals(2)
                .suffix(unit),
        )
        .changed()
    })
}

/// The four sides as arrows that are lit where there are doors, each the
/// way the side looks in the plan of a lift turned by `rotation`.
fn sides(ui: &mut egui::Ui, text: &str, rotation: f64, doors: &mut Vec<LiftSide>) -> bool {
    let order = plan_sides(rotation);
    let mut on = order.map(|(s, _)| doors.contains(&s));
    let options = order.map(|(s, icon)| (icon, s.label()));
    if !crate::props::toggle_icons(ui, text, &mut on, &options) {
        return false;
    }
    *doors = LiftSide::ALL
        .into_iter()
        .filter(|s| order.iter().zip(on).any(|((o, _), v)| o == s && v))
        .collect();
    true
}

/// The sides that look left, down, up and right in the plan.
fn plan_sides(rotation: f64) -> [(LiftSide, &'static str); 4] {
    // LiftSide::ALL goes round anticlockwise from the bottom
    let quarters = (rotation / 90.0).round() as i64;
    [
        (3, "arrow-left"),
        (0, "arrow-down"),
        (2, "arrow-up"),
        (1, "arrow-right"),
    ]
    .map(|(way, icon)| {
        let side = (way - quarters).rem_euclid(4) as usize;
        (LiftSide::ALL[side], icon)
    })
}

/// A lift's Properties. Returns the undo label of what changed, empty when
/// nothing did.
pub fn fields(ui: &mut egui::Ui, model: &Model, l: &mut Lift) -> &'static str {
    let t = crate::i18n::tr;
    let mut label = "";
    let before = (l.load, l.car);
    let mut kind = None;
    crate::props::Combo::new("Take over the sizes of")
        .selected_text(t("Pick a kind…"))
        .height(420.0)
        .show_ui(ui, |ui| {
            for k in &KINDS {
                if ui.selectable_label(false, t(k.label)).clicked() {
                    kind = Some(k);
                }
            }
        });
    if let Some(k) = kind {
        l.become_kind(k);
        return "Elevator kind";
    }
    let was = l.drive;
    if pick(ui, "Drive", &mut l.drive, &LiftDrive::ALL, LiftDrive::label) {
        label = "Elevator drive";
        if l.drive == LiftDrive::Vacuum {
            // the tube decides its car
            let tube = l.tube.get_or_insert_with(LiftTube::default);
            let c = tube.cabin_in();
            (l.car, l.door) = ([c, c, 2.05], [0.6, 1.95]);
        } else if was == LiftDrive::Vacuum {
            l.tube = None;
            (l.car, l.door) = ([0.8, 0.95, 2.0], [0.7, 2.0]);
        }
    }
    let vacuum = l.is_vacuum();
    if plain(ui, "Rated load", &mut l.load, (50.0, 10000.0, 5.0), " kg") {
        l.persons = None;
        label = "Elevator load";
    }
    let mut n = l.persons_in();
    if crate::props::row(ui, "Persons", |ui| {
        crate::props::fill(ui, egui::DragValue::new(&mut n).range(1..=130)).changed()
    }) {
        l.persons = Some(n);
        label = "Elevator persons";
    }
    if plain(ui, "Rated speed", &mut l.speed, (0.05, 10.0, 0.01), " m/s") {
        label = "Elevator speed";
    }
    if crate::props::switch(ui, &mut l.fire, t("Firefighters' elevator")).changed()
        || crate::props::switch(ui, &mut l.evacuation, t("Evacuation elevator")).changed()
        || crate::props::switch(ui, &mut l.goods, t("Goods elevator with people")).changed()
    {
        label = "Elevator use";
    }

    if crate::props::subsection(ui, "lift.car", "Elevator car", true) {
        if let (true, Some(tube)) = (vacuum, &mut l.tube) {
            let mut c = tube.cabin_in();
            if size(ui, "Tube diameter", &mut tube.diameter, 0.5, 3.0) {
                label = "Elevator tube";
            }
            if size(ui, "Cabin diameter", &mut c, 0.4, tube.diameter - 0.08) {
                tube.cabin = Some(c);
                label = "Elevator tube";
            }
            if crate::props::row(ui, "Frame posts", |ui| {
                crate::props::fill(ui, egui::DragValue::new(&mut tube.posts).range(0..=12))
                    .changed()
            }) {
                label = "Elevator tube";
            }
            let c = tube.cabin_in();
            (l.car[0], l.car[1]) = (c, c);
        } else {
            if size(ui, "Car width", &mut l.car[0], 0.5, 6.0) {
                label = "Elevator car";
            }
            if size(ui, "Car depth", &mut l.car[1], 0.5, 8.0) {
                label = "Elevator car";
            }
        }
        if size(ui, "Car height", &mut l.car[2], 1.8, 5.0) {
            label = "Elevator car";
        }
        if !vacuum && crate::props::switch(ui, &mut l.glass_car, t("Glass car")).changed() {
            label = "Elevator car";
        }
    }

    if crate::props::subsection(ui, "lift.doors", "Elevator doors", true) {
        if size(ui, "Door width", &mut l.door[0], 0.4, 5.0)
            | size(ui, "Door height", &mut l.door[1], 1.6, 4.5)
        {
            label = "Elevator doors";
        }
        if let (true, Some(tube)) = (vacuum, &mut l.tube) {
            if crate::props::choice(
                ui,
                "elevator\u{4}Opening",
                &mut tube.swing,
                &[
                    (false, "Sliding", "The door slides round the tube"),
                    (true, "Swinging", "The door swings out"),
                ],
            ) {
                label = "Elevator doors";
            }
        } else {
            if crate::props::choice(
                ui,
                "elevator\u{4}Opening",
                &mut l.centre_opening,
                &[
                    (false, "To one side", "All panels slide to one side"),
                    (true, "In the middle", "The panels part in the middle"),
                ],
            ) {
                l.panels = l.panels_in();
                label = "Elevator doors";
            }
            let mut n = l.panels_in();
            let options: &[(u32, &str, &str)] = if l.centre_opening {
                &[(2, "2", ""), (4, "4", "")]
            } else {
                &[(1, "1", ""), (2, "2", ""), (3, "3", "")]
            };
            if crate::props::choice(ui, "Door panels", &mut n, options) {
                l.panels = n;
                label = "Elevator doors";
            }
        }
        let was = l.doors.clone();
        if sides(ui, "Doors on sides", l.rotation, &mut l.doors) {
            // a stop set by hand to what the rest now have is one of them
            let own = std::mem::take(&mut l.stops);
            l.stops = own
                .into_iter()
                .filter(|s| s.offset != 0.0 || (s.doors != l.doors && s.doors != was))
                .collect();
            label = "Elevator doors";
        }
    }

    if crate::props::subsection(ui, "lift.stops", "Elevator stops", true) {
        let s = stop_fields(ui, model, l);
        if !s.is_empty() {
            label = s;
        }
    }

    if !vacuum && crate::props::subsection(ui, "lift.shaft", "Elevator shaft", true) {
        let s = shaft_fields(ui, model, l);
        if !s.is_empty() {
            label = s;
        }
    }

    if !l.is_vacuum() && l.drive != LiftDrive::Home {
        let own = model
            .project_info()
            .map_or(&[][..], |(_, p)| p.fire_params.as_slice());
        let rules = Rules::read(own);
        if let (Some(r), true) = (&rules, before != (l.load, l.car)) {
            l.persons = Some(r.persons(l).max(1));
        }
        if crate::props::subsection(ui, "lift.check", "Car check", true) {
            check_lines(ui, model, l, rules.as_ref());
        }
    }

    let lay = l.layout(model);
    let [a, b] = lay.clear;
    let len = crate::units::len;
    crate::props::note(
        ui,
        format!(
            "{}: {} × {}; {}: {}",
            t(if vacuum {
                "Tube outside"
            } else {
                "Shaft clear size"
            }),
            len(a),
            len(b),
            t("travel"),
            len(l.travel(model))
        ),
    );
    for p in l.problems(model) {
        ui.colored_label(ui.visuals().warn_fg_color, t(p));
    }
    label
}

/// What the norm says of the car, the persons, the pit and the glass.
fn check_lines(ui: &mut egui::Ui, model: &Model, l: &Lift, rules: Option<&Rules>) {
    let t = crate::i18n::tr;
    let Some(rules) = rules else {
        crate::props::note(
            ui,
            t("The tables of STN EN 81-20 are not read: Manage › Norm tables."),
        );
        return;
    };
    let c = rules.check(l, model);
    let num = crate::i18n::num;
    let m2 = |v: f64| format!("{} m²", num(v, 2));
    let bad = ui.visuals().error_fg_color;
    let mut line = |ok: bool, text: String| {
        if ok {
            ui.label(format!("✔ {text}"));
        } else {
            ui.colored_label(bad, format!("× {text}"));
        }
    };
    let area = t("Car floor area");
    match c.area_max {
        Some(max) => line(
            c.area_ok(),
            format!(
                "{area}: {} {} {}",
                m2(c.area),
                if c.area_ok() { "≤" } else { ">" },
                m2(max)
            ),
        ),
        None => line(
            false,
            t("The load is less than the smallest one the standard allows."),
        ),
    }
    let n = l.persons_in();
    line(
        n <= c.persons_max,
        format!(
            "{}: {n} {} {}",
            t("Persons"),
            if n <= c.persons_max { "≤" } else { ">" },
            c.persons_max
        ),
    );
    if let Some(apron) = c.apron {
        let ok = l.pit_in() >= apron - 1e-9;
        line(
            ok,
            format!(
                "{}: {} {} {} ({})",
                t("Pit"),
                crate::units::len(l.pit_in()),
                if ok { "≥" } else { "<" },
                crate::units::len(apron),
                t("the apron under the car's sill")
            ),
        );
    }
    if let Some(kg) = c.design_load {
        crate::props::note(
            ui,
            format!(
                "{}: {} kg",
                t("Load the car, its frame and the safety gear are designed for"),
                num(kg, 0)
            ),
        );
    }
    if !c.roof_gaps.is_empty() {
        let gaps: Vec<String> = c
            .roof_gaps
            .iter()
            .map(|(s, v)| format!("{} {}", t(s.label()).to_lowercase(), crate::units::len(*v)))
            .collect();
        crate::props::note(
            ui,
            format!(
                "{}: {}",
                t("A railing on the car's roof, the gap to the shaft wall"),
                gaps.join(", ")
            ),
        );
    }
    if let Some(g) = &c.glass {
        let mut text = format!(
            "{}: {} {}, {} {} mm",
            t("Glass of the car's walls, one pane each, at least"),
            t("laminated toughened"),
            g.toughened,
            t("laminated"),
            g.laminated
        );
        if let Some((a, b)) = g.handrail {
            text += &format!(
                "; {} {}–{}",
                t("a handrail at a height of"),
                crate::units::len(a),
                crate::units::len(b)
            );
        }
        crate::props::note(ui, text);
    } else if l.glass_car {
        crate::props::note(
            ui,
            t("The car's glass walls are larger than the standard's table: divide them or have the glass tested."),
        );
    }
}

/// The stops, the highest first, each with its doors; half-landings added,
/// moved and taken out.
fn stop_fields(ui: &mut egui::Ui, model: &Model, l: &mut Lift) -> &'static str {
    let t = crate::i18n::tr;
    let mut label = "";
    let name = |id: ElementId| model.get(id).map_or(String::new(), |e| e.name.clone());
    let z = |id: ElementId| model.level(id).map_or(0.0, |l| l.elevation);
    let mut levels: Vec<ElementId> = model.levels().map(|(e, _)| e.id).collect();
    levels.sort_by(|a, b| z(*a).total_cmp(&z(*b)));
    let top = l.top(model);
    let mut set = None;
    for (text, now, low) in [("Highest stop", top, false), ("Lowest stop", l.level, true)] {
        crate::props::Combo::new(text)
            .selected_text(name(now))
            .show_ui(ui, |ui| {
                for id in levels.iter().rev() {
                    let fits = if low {
                        z(*id) < z(top)
                    } else {
                        z(*id) > z(l.level)
                    };
                    if fits && ui.selectable_label(*id == now, name(*id)).clicked() {
                        set = Some((low, *id));
                    }
                }
            });
    }
    if let Some((low, id)) = set {
        if low {
            l.top_level = Some(top);
            l.level = id;
        } else {
            l.top_level = Some(id);
        }
        // half-landings out of its way go with it
        let (a, b) = (z(l.level), z(l.top(model)));
        l.stops
            .retain(|s| z(s.level) + s.offset > a - 1e-6 && z(s.level) + s.offset < b + 1e-6);
        return "Elevator stops";
    }
    if size(ui, "Base offset", &mut l.base_offset, -20.0, 20.0) {
        label = "Elevator height";
    }
    let stops = l.stops_in(model);
    let mut gone = None;
    for (i, s) in stops.iter().enumerate().rev() {
        let mut doors = s.doors.clone();
        ui.push_id(i, |ui| {
            let half = s.offset != 0.0;
            let text = if half {
                format!("{} +{}", name(s.level), crate::units::len(s.offset))
            } else {
                name(s.level)
            };
            if sides(ui, &text, l.rotation, &mut doors) {
                l.set_stop(s.level, s.offset, doors);
                label = "Elevator stop doors";
            }
            if !half {
                return;
            }
            let mut v = s.offset;
            let at = |x: &creabim_core::lift::LiftStop| x.level == s.level && x.offset == s.offset;
            if size(ui, "Above the floor", &mut v, 0.1, 20.0) {
                if let Some(x) = l.stops.iter_mut().find(|x| at(x)) {
                    x.offset = v;
                }
                label = "Elevator half-landing";
            }
            if crate::props::action(ui, "", "Remove the half-landing stop", "", true).clicked() {
                gone = l.stops.iter().position(at);
            }
        });
    }
    if let Some(i) = gone {
        l.stops.remove(i);
        label = "Elevator half-landing";
    }
    if crate::props::action(
        ui,
        "",
        "Add a half-landing stop",
        "A stop between two storeys, on a stair's half-landing, with doors on the side you pick",
        true,
    )
    .clicked()
    {
        add_half(model, l);
        label = "Elevator half-landing";
    }
    crate::props::note(
        ui,
        t("No arrow lit: the elevator goes past that storey without stopping."),
    );
    label
}

/// A stop half way up the lowest storey that has none yet, its doors
/// behind: a stair's half-landing is mostly across from its floors.
fn add_half(model: &Model, l: &mut Lift) {
    let stops = l.stops_in(model);
    let floors: Vec<_> = stops.iter().filter(|s| s.offset == 0.0).collect();
    let free = floors.windows(2).find(|w| {
        !stops
            .iter()
            .any(|s| s.offset != 0.0 && s.z > w[0].z && s.z < w[1].z)
    });
    let (level, offset) = match (free, floors.first()) {
        (Some(w), _) => (w[0].level, (w[1].z - w[0].z) / 2.0),
        (None, Some(s)) => (s.level, 1.0),
        _ => return,
    };
    let side = [LiftSide::Back, LiftSide::Right, LiftSide::Left]
        .into_iter()
        .find(|s| !l.doors.contains(s) && *s != l.counterweight)
        .unwrap_or(LiftSide::Back);
    l.set_stop(level, offset, vec![side]);
}

fn shaft_fields(ui: &mut egui::Ui, model: &Model, l: &mut Lift) -> &'static str {
    let mut label = "";
    let mut to = l.shaft;
    if pick(ui, "Shaft", &mut to, &LiftShaft::ALL, LiftShaft::label) {
        set_shaft(l, to);
        label = "Elevator shaft";
    }
    if l.shaft != LiftShaft::Drawn && size(ui, "Shaft walls", &mut l.thickness, 0.01, 1.0) {
        label = "Elevator shaft";
    }
    let clear = l.layout(model).clear;
    let need = {
        let stops = l.stops_in(model);
        l.clear_needed(&l.door_sides(&stops))
    };
    for (i, text) in ["Shaft clear width", "Shaft clear depth"]
        .into_iter()
        .enumerate()
    {
        let mut own = None;
        if own_size(ui, text, &mut own, clear[i], (0.5, 10.0)) {
            let mut c = clear;
            c[i] = own.unwrap_or(c[i]);
            l.clear = Some(c);
            label = "Elevator shaft";
        }
    }
    if l.clear.is_some_and(|c| c != need)
        && crate::props::action(ui, "", "Shaft as the car needs", GUIDE, true).clicked()
    {
        l.clear = None;
        label = "Elevator shaft";
    }
    let (pit, head) = (l.pit_in(), l.headroom_in());
    if own_size(ui, "Pit depth", &mut l.pit, pit, (0.0, 10.0)) {
        label = "Elevator pit";
    }
    if own_size(ui, "Headroom", &mut l.headroom, head, (1.8, 15.0)) {
        label = "Elevator headroom";
    }
    let jack = l.drive == LiftDrive::Hydraulic;
    let text = match l.drive {
        LiftDrive::Home => "Guide column",
        _ if jack => "Hydraulic jack",
        _ => "Counterweight",
    };
    if pick(
        ui,
        text,
        &mut l.counterweight,
        &LiftSide::ALL,
        LiftSide::label,
    ) {
        label = "Elevator counterweight";
    }
    if l.shaft != LiftShaft::Drawn {
        let mut room = l.room_in();
        if pick(
            ui,
            "Machine room",
            &mut room,
            &MachineRoom::ALL,
            MachineRoom::label,
        ) {
            l.machine_room = Some(room);
            label = "Elevator machine room";
        }
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::Level;

    fn house(n: usize) -> (Document, Vec<ElementId>) {
        let mut doc = Document::new();
        let mut ids = vec![];
        for i in 0..n {
            let e = Element::new(
                format!("L{i}"),
                ElementKind::Level(Level {
                    elevation: 3.0 * i as f64,
                    height: 3.0,
                }),
            );
            ids.push(e.id);
            doc.commit(Transaction::new("l").insert(e)).unwrap();
        }
        (doc, ids)
    }

    #[test]
    fn a_click_sets_the_elevator_the_bar_shows() {
        let (mut doc, l) = house(3);
        let mut st = PlanState::default();
        let mut sel = crate::selection::Selection::default();
        let d = &mut st.members.lift;
        assert!(action(d, "lift.kind", "4") && action(d, "lift.doors", "2"));
        assert!(!action(d, "stair.shape", "1"));
        d.turn();
        click(&mut doc, l[0], DVec2::new(2.0, 3.0), &mut st, &mut sel).unwrap();
        let ElementKind::Lift(x) = &doc.model().get(sel.active.unwrap()).unwrap().kind else {
            panic!()
        };
        assert_eq!((x.load, x.rotation), (800.0, 90.0));
        assert_eq!(x.doors, [LiftSide::Front, LiftSide::Left]);
        assert!(x.problems(doc.model()).is_empty());
        for k in ["lift.kind", "lift.doors", "lift.shaft"] {
            let items = menu_items(&st.members.lift, k).unwrap();
            assert_eq!(items.iter().filter(|i| i.2).count(), 1);
        }
    }

    #[test]
    fn the_arrows_point_as_the_plan_shows() {
        let side = |r: f64, icon: &str| plan_sides(r).iter().find(|s| s.1 == icon).unwrap().0;
        assert_eq!(side(0.0, "arrow-down"), LiftSide::Front);
        assert_eq!(side(0.0, "arrow-left"), LiftSide::Left);
        // a quarter anticlockwise its front looks right
        assert_eq!(side(90.0, "arrow-right"), LiftSide::Front);
        assert_eq!(side(270.0, "arrow-left"), LiftSide::Front);
        assert_eq!(side(180.0, "arrow-up"), LiftSide::Front);
    }

    #[test]
    fn half_landings_go_one_to_a_storey_across_from_the_doors() {
        let (doc, l) = house(3);
        let mut x = Lift::new(l[0], DVec2::ZERO, &KINDS[2]);
        x.top_level = Some(l[2]);
        add_half(doc.model(), &mut x);
        add_half(doc.model(), &mut x);
        let z: Vec<f64> = x.stops_in(doc.model()).iter().map(|s| s.z).collect();
        assert_eq!(z, [0.0, 1.5, 3.0, 4.5, 6.0]);
        assert_eq!(x.stops[0].doors, [LiftSide::Back]);
        assert!(x.problems(doc.model()).is_empty());
    }
}
