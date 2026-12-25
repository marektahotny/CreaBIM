//! The Statika tab's timber roof and steel members (George 2026-11-26):
//! the bar's section, grade, slope and turnbuckle for the member the
//! Beam or Column tool draws, and setting a new beam or column up as it.

use super::CreaBimApp;
use crate::memberstool::MemberSettings;
use crate::ui_model::Item;
use creabim_core::framing::{self, Framing, Role};
use creabim_core::{Beam, Column};
use glam::DVec3;
use serde_json::json;

/// Timber strength classes (STN EN 338, STN EN 14080) and steel grades
/// (STN EN 10025-2) to pick by name.
/// Timber strength classes by kind of timber: EN 338:2016 tab. 1 (C),
/// tab. 2 (T), tab. 3 (D) and EN 14080 glulam (GL). Each group: menu
/// title, the short kind shown beside a chosen class, the classes.
pub const TIMBER_GROUPS: [(&str, &str, &[&str]); 4] = [
    (
        "Softwood – sawn timber (C, graded in bending)",
        "softwood",
        &[
            "C14", "C16", "C18", "C20", "C22", "C24", "C27", "C30", "C35", "C40", "C45", "C50",
        ],
    ),
    (
        "Softwood – lamellas (T, graded in tension)",
        "softwood lamellas",
        &[
            "T8", "T9", "T10", "T11", "T12", "T13", "T14", "T14,5", "T15", "T16", "T18", "T21",
            "T22", "T24", "T26", "T27", "T28", "T30",
        ],
    ),
    (
        "Hardwood (D, graded in bending)",
        "hardwood",
        &[
            "D18", "D24", "D27", "D30", "D35", "D40", "D45", "D50", "D55", "D60", "D65", "D70",
            "D75", "D80",
        ],
    ),
    (
        "Glued laminated timber (GL)",
        "glulam",
        &[
            "GL24h", "GL28h", "GL32h", "GL36h", "GL24c", "GL28c", "GL32c", "GL36c",
        ],
    ),
];

/// "C24 – ihličnaté": the class with the kind of timber it belongs to.
pub fn timber_grade_label(grade: &str) -> String {
    match TIMBER_GROUPS.iter().find(|g| g.2.contains(&grade)) {
        Some(g) => format!("{grade} – {}", crate::i18n::t(g.1)),
        None => grade.to_string(),
    }
}
pub const STEEL_GRADES: [&str; 3] = ["S235", "S275", "S355"];

/// The grades a tie rod of `section` ("M20") comes in (its ETA's Annex
/// B2, B11); every grade for a size not known.
fn tie_grades(section: &str) -> Vec<&'static str> {
    framing::tie_rod(section).map_or_else(|| framing::TIE_GRADES.to_vec(), |t| t.grades())
}

/// A tie rod's grade kept if its new size comes in it, else S460 (every
/// size's).
fn fit_tie_grade(f: &mut Framing) {
    if f.role == Role::TieRod && !tie_grades(&f.section).contains(&f.grade.as_str()) {
        f.grade = "S460".into();
    }
}

/// A member changed into or out of a tie rod takes its new kind's section
/// and grade: a tie rod's sizes are its system's, not the round bars'.
fn switch_role(f: &mut Framing, role: Role) {
    let was = f.role;
    f.role = role;
    if (was == Role::TieRod) != (role == Role::TieRod) {
        f.section = role.default_section().into();
        f.grade = role.default_grade().into();
        f.turnbuckle = role == Role::BracingRod;
        f.couplers = 0;
    }
}

/// The bar while a member is drawn.
pub fn tool_options(m: &MemberSettings) -> Vec<serde_json::Value> {
    let Some(f) = &m.framing else {
        return vec![];
    };
    let mut v = vec![
        json!({
            "kind": "menu", "key": "framing.role", "label": "Member",
            "value": f.role.label(), "icon": f.role.icon(),
            "hint": "What is drawn: the roof's timber (rafter, purlin, wall plate, post…) or a steel column, beam, bracing rod or tie rod",
        }),
        json!({
            "kind": "menu", "key": "framing.section", "label": "Cross-section",
            "value": f.section, "icon": "profile",
            "hint": "Its section from the makers' tables: KVH (DEKWOOD), IPE, HEA, HEB, UPN (STAD), hollow sections and angles (Ferona), round bars; or a timber b/h typed below",
        }),
    ];
    if f.role.is_timber() {
        let s = framing::section(&f.section);
        let (b, h) = s.map_or((0.1, 0.16), |s| (s.b, s.h));
        v.push(json!({
            "kind": "number", "key": "member.framing_b", "label": "b", "value": b,
            "unit": "m", "step": 0.01, "min": 0.02, "max": 0.5,
            "hint": "Width of the timber section as the structural drawing gives it",
        }));
        v.push(json!({
            "kind": "number", "key": "member.framing_h", "label": "h", "value": h,
            "unit": "m", "step": 0.01, "min": 0.02, "max": 1.0,
            "hint": "Height of the timber section as the structural drawing gives it",
        }));
    }
    v.push(json!({
        "kind": "menu", "key": "framing.grade", "label": "Grade",
        "value": if f.role.is_timber() { timber_grade_label(&f.grade) } else { f.grade.clone() },
        "hint": "Strength class (C24, GL24h) or steel grade (S235, S355): kept with the member for a later calculation",
    }));
    if !f.role.is_column() {
        v.push(json!({
            "kind": "number", "key": "member.framing_angle", "label": "Pitch", "value": m.framing_angle,
            "unit": "°", "step": 1.0, "min": -80.0, "max": 80.0,
            "hint": "How steeply it climbs from the first point clicked to the second: 0 level, a rafter at the roof's pitch",
        }));
    }
    if f.role == Role::BracingRod {
        v.push(json!({
            "kind": "toggle", "id": "member:framing.turnbuckle", "label": "Turnbuckle",
            "on": f.turnbuckle, "icon": "link",
            "hint": "A turnbuckle to DIN 1478 at the rod's middle, for its thread (M12–M30)",
        }));
    }
    if f.role == Role::TieRod {
        v.push(json!({
            "kind": "number", "key": "member.framing_couplers", "label": "Couplers",
            "value": f.couplers as f64, "unit": "", "step": 1.0, "min": 0.0, "max": 9.0,
            "hint": "How many couplers join the tie rod's pieces of rod (none: one rod between the fork ends)",
        }));
    }
    if f.role == Role::Collar {
        v.push(json!({
            "kind": "toggle", "id": "member:framing.pair", "label": "Pair",
            "on": m.framing_pair, "icon": "columns-2",
            "hint": "Two collar ties, one each side of the rafter, apart by the rafter's width",
        }));
    }
    v
}

/// A number typed in the bar; false when it isn't a member's.
pub fn set_option(m: &mut MemberSettings, key: &str, v: f64) -> bool {
    match key {
        "framing_angle" => m.framing_angle = v.clamp(-80.0, 80.0),
        "framing_couplers" => {
            if let Some(f) = &mut m.framing {
                f.couplers = v.round().clamp(0.0, 9.0) as u8;
            }
        }
        "framing_b" | "framing_h" => {
            let Some(f) = &mut m.framing else { return true };
            let s = framing::section(&f.section);
            let (mut b, mut h) = s.map_or((0.1, 0.16), |s| (s.b, s.h));
            if key == "framing_b" {
                b = v.clamp(0.02, 0.5);
            } else {
                h = v.clamp(0.02, 1.0);
            }
            f.section = format!("{:.0}/{:.0}", b * 1000.0, h * 1000.0);
            // a maker's size typed again takes its name back
            if let Some(k) = framing::timber_sections()
                .into_iter()
                .find(|k| (k.b - b).abs() < 5e-4 && (k.h - h).abs() < 5e-4)
            {
                f.section = k.name;
            }
        }
        _ => return false,
    }
    true
}

/// A toggle in the bar; false when it isn't a member's.
pub fn toggle_option(m: &mut MemberSettings, what: &str) -> bool {
    if what == "framing.pair" {
        m.framing_pair = !m.framing_pair;
        return true;
    }
    if what != "framing.turnbuckle" {
        return false;
    }
    if let Some(f) = &mut m.framing {
        f.turnbuckle = !f.turnbuckle;
    }
    true
}

/// The bar's menus.
pub fn menu_items(m: &MemberSettings, key: &str) -> Option<Vec<Item>> {
    let f = m.framing.as_ref();
    Some(match key {
        "framing.role" => Role::ALL
            .iter()
            .enumerate()
            .flat_map(|(i, r)| {
                let item = Item::new(format!("framing.role:{i}"), r.label())
                    .icon(r.icon())
                    .checked(f.map(|f| f.role) == Some(*r));
                if i == Role::TIMBER.len() {
                    vec![Item::Separator, item]
                } else {
                    vec![item]
                }
            })
            .collect(),
        "framing.section" => {
            let now = f.map(|f| f.section.clone()).unwrap_or_default();
            let item =
                |n: String| Item::new(format!("framing.section:{n}"), n.clone()).checked(n == now);
            if f.is_some_and(|f| f.role.is_timber()) {
                // the sellers' KVH, then the sawn sizes of STN 49 1111
                let mut v: Vec<Item> = vec![];
                for s in framing::timber_sections() {
                    if s.source != "DEKWOOD KVH" && v.len() == framing::KVH.len() {
                        v.push(Item::Separator);
                    }
                    v.push(item(s.name));
                }
                v
            } else {
                let all = framing::steel_sections();
                let family = |p: &str| -> Vec<Item> {
                    all.iter()
                        .filter(|s| s.name.starts_with(p))
                        .map(|s| item(s.name.clone()))
                        .collect()
                };
                // hollow sections: cold formed (EN 10219) and hot finished
                // (EN 10210) apart, each grouped by its first size (SHS by
                // side, RHS by height)
                let hollow = |p: &str| -> Vec<Item> {
                    let group = |hot: bool| -> Vec<Item> {
                        let mut groups: Vec<(String, Vec<Item>)> = vec![];
                        for s in all
                            .iter()
                            .filter(|s| s.name.starts_with(p) && s.hot_finished == hot)
                        {
                            let key = if p == "SHS " {
                                format!("{p}{:.0}×{:.0}", s.h * 1000.0, s.b * 1000.0)
                            } else {
                                format!("{p}{:.0}×…", s.h * 1000.0)
                            };
                            match groups.iter_mut().find(|g| g.0 == key) {
                                Some(g) => g.1.push(item(s.name.clone())),
                                None => groups.push((key, vec![item(s.name.clone())])),
                            }
                        }
                        groups.sort_by(|x, y| {
                            let n = |k: &str| {
                                k[p.len()..]
                                    .split('×')
                                    .next()
                                    .and_then(|v| v.parse::<f64>().ok())
                                    .unwrap_or(0.0)
                            };
                            n(&x.0).total_cmp(&n(&y.0))
                        });
                        groups
                            .into_iter()
                            .map(|(k, items)| Item::sub(k, items))
                            .collect()
                    };
                    vec![
                        Item::sub("Cold formed (EN 10219)", group(false)),
                        Item::sub("Hot finished (EN 10210)", group(true)),
                    ]
                };
                let rod = f.is_some_and(|f| f.role == Role::BracingRod);
                if f.is_some_and(|f| f.role == Role::TieRod) {
                    framing::section_names(Role::TieRod)
                        .into_iter()
                        .map(item)
                        .collect()
                } else if rod {
                    family("Ø")
                } else {
                    vec![
                        Item::sub("IPE", family("IPE ")),
                        Item::sub("HEA", family("HEA ")),
                        Item::sub("HEB", family("HEB ")),
                        Item::sub("UPN", family("UPN ")),
                        Item::sub("SHS", hollow("SHS ")),
                        Item::sub("RHS", hollow("RHS ")),
                        Item::sub("L", family("L ")),
                        Item::sub("Round bars", family("Ø")),
                    ]
                }
            }
        }
        "framing.grade" => {
            let timber = f.is_none_or(|f| f.role.is_timber());
            let item = |g: &str| {
                Item::new(format!("framing.grade:{g}"), g).checked(f.is_some_and(|f| f.grade == g))
            };
            if timber {
                TIMBER_GROUPS
                    .iter()
                    .map(|(title, _, grades)| {
                        Item::sub(*title, grades.iter().map(|g| item(g)).collect())
                    })
                    .collect()
            } else if f.is_some_and(|f| f.role == Role::TieRod) {
                tie_grades(f.map(|f| f.section.as_str()).unwrap_or_default())
                    .into_iter()
                    .map(item)
                    .collect()
            } else {
                STEEL_GRADES.iter().map(|g| item(g)).collect()
            }
        }
        _ => return None,
    })
}

impl CreaBimApp {
    /// `framing.section:` and `framing.grade:` from the bar.
    pub(super) fn framing_action(&mut self, head: &str, arg: &str) -> bool {
        let Some(f) = &mut self.plan.members.framing else {
            return matches!(head, "framing.section" | "framing.grade");
        };
        match head {
            "framing.section" => {
                if framing::section(arg).is_some() {
                    f.section = arg.to_string();
                    if f.role == Role::BracingRod {
                        f.turnbuckle &= framing::section(arg)
                            .and_then(|s| framing::turnbuckle_for(s.b))
                            .is_some();
                    }
                    fit_tie_grade(f);
                }
            }
            "framing.grade" => f.grade = arg.to_string(),
            _ => return false,
        }
        true
    }
}

/// Make `b`, drawn from its start to its end, the member `f`: its
/// section, the slope it climbs at from its start, and a sloped one's
/// section square to its axis.
pub fn make_beam(b: &mut Beam, f: &Framing, angle: f64) {
    let mut e = creabim_core::Element::new("", creabim_core::ElementKind::Beam(b.clone()));
    framing::apply(&mut e, f.clone());
    if let creabim_core::ElementKind::Beam(x) = e.kind {
        *b = x;
    }
    if f.role.slopes() && angle.abs() > 1e-6 {
        let rise = framing::rise_for(b.start, b.end, angle);
        b.rise = [0.0, rise];
        b.up = up_of(b);
    }
}

/// The section's up for a sloped beam: square to its axis, in the upright
/// plane through it.
pub fn up_of(b: &Beam) -> Option<DVec3> {
    let d = (b.end - b.start)
        .extend(b.rise[1] - b.rise[0])
        .normalize_or_zero();
    let side = DVec3::Z.cross(d).normalize_or_zero();
    if side == DVec3::ZERO {
        return None;
    }
    let up = d.cross(side).normalize_or_zero();
    Some(if up.z < 0.0 { -up } else { up })
}

/// Make `c` the member `f`.
pub fn make_column(c: &mut Column, f: &Framing) {
    let mut e = creabim_core::Element::new("", creabim_core::ElementKind::Column(c.clone()));
    framing::apply(&mut e, f.clone());
    if let creabim_core::ElementKind::Column(x) = e.kind {
        *c = x;
    }
}

/// The name a new member takes.
/// The member's name in the app's language (Krokva, Oceľový stĺp…).
pub fn name_of(f: &Framing) -> String {
    crate::i18n::tr(f.role.label())
}

/// A collar tie `e` as two, one each side of the rafter it is drawn
/// across (George 2026-11-27: kleštiny 2 ks, one on each face): apart by
/// the width of a rafter at either of its ends, or the default rafter's.
pub fn pair(
    model: &creabim_core::Model,
    e: &creabim_core::Element,
) -> (creabim_core::Element, creabim_core::Element) {
    use creabim_core::ElementKind;
    let ElementKind::Beam(b) = &e.kind else {
        return (e.clone(), e.clone());
    };
    let near = |q: glam::DVec2| {
        model.iter().find_map(|o| {
            let ElementKind::Beam(r) = &o.kind else {
                return None;
            };
            let f = r.framing.as_ref()?;
            if !matches!(f.role, Role::Rafter | Role::HipRafter | Role::ValleyRafter) {
                return None;
            }
            let d = r.end - r.start;
            let t = ((q - r.start).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
            (r.start + d * t)
                .distance(q)
                .lt(&(r.width / 2.0 + 0.05))
                .then_some(r.width)
        })
    };
    let gap = near(b.start)
        .or_else(|| near(b.end))
        .or_else(|| framing::section(Role::Rafter.default_section()).map(|s| s.b))
        .unwrap_or(0.0);
    let across =
        (b.end - b.start).normalize_or(glam::DVec2::X).perp() * (gap / 2.0 + b.width / 2.0);
    let shifted = |k: f64| {
        let mut x = e.clone();
        x.id = creabim_core::ElementId::new();
        if let ElementKind::Beam(xb) = &mut x.kind {
            xb.start += across * k;
            xb.end += across * k;
        }
        x
    };
    (shifted(1.0), shifted(-1.0))
}

/// The rows choosing how each end of a timber beam is cut, with an
/// angle's degrees and a lap's length; whether one changed.
fn end_cuts(ui: &mut eframe::egui::Ui, f: &mut Framing) -> bool {
    use creabim_core::framing::EndCut;
    let tr = crate::i18n::tr;
    let mut changed = false;
    for (k, title) in [(0, "Start cut"), (1, "End cut")] {
        let now = f.cuts[k];
        crate::props::Combo::new(title)
            .selected_text(tr(now.label()))
            .show_ui(ui, |ui| {
                for c in EndCut::ALL {
                    if ui
                        .selectable_label(now.same_kind(c), tr(c.label()))
                        .clicked()
                        && !now.same_kind(c)
                    {
                        f.cuts[k] = c;
                        changed = true;
                    }
                }
            });
        match &mut f.cuts[k] {
            EndCut::Angle(deg) => {
                changed |= crate::props::row(ui, "Cut angle", |ui| {
                    crate::props::fill(
                        ui,
                        eframe::egui::DragValue::new(deg)
                            .speed(0.5)
                            .range(5.0..=175.0)
                            .suffix("°"),
                    )
                    .changed()
                });
            }
            EndCut::Lap {
                length,
                upper,
                style,
            } => {
                let now = *style;
                crate::props::Combo::new("Lap kind")
                    .selected_text(tr(now.label()))
                    .show_ui(ui, |ui| {
                        for c in creabim_core::framing::LapStyle::ALL {
                            if ui.selectable_label(now == c, tr(c.label())).clicked() && now != c {
                                *style = c;
                                changed = true;
                            }
                        }
                    });
                changed |= crate::props::row(ui, "Lap length", |ui| {
                    crate::props::fill(ui, crate::units::drag(length).range(0.0..=3.0)).changed()
                });
                if *length <= 1e-6 {
                    ui.weak(tr("0: twice the member's depth (2v)"));
                }
                changed |= crate::props::check(
                    ui,
                    "Upper half runs on",
                    upper,
                    tr("Off: the lower half of this end runs on under the other piece"),
                )
                .changed();
            }
            _ => {}
        }
        // a tenon on a cut of one face (George 2026-11-27: a knee brace)
        if matches!(
            f.cuts[k],
            EndCut::Square | EndCut::Plumb | EndCut::Level | EndCut::Angle(_)
        ) {
            let mut on = f.tenons[k] > 0.0;
            if crate::props::check(ui, title, &mut on, tr("Tenon"))
                .on_hover_text(tr(
                    "A third of the member's width thick, the whole cut face high; \
                     its length a quarter to a half of the depth (Tesařské spoje)",
                ))
                .changed()
            {
                let h = creabim_core::framing::section(&f.section).map_or(0.1, |s| s.h);
                f.tenons[k] = if on { h / 2.0 } else { 0.0 };
                changed = true;
            }
            if on {
                changed |= crate::props::row(ui, "Tenon length", |ui| {
                    crate::props::fill(ui, crate::units::drag(&mut f.tenons[k]).range(0.01..=0.5))
                        .changed()
                });
            }
        }
    }
    if matches!(
        f.role,
        Role::Rafter | Role::HipRafter | Role::ValleyRafter | Role::Sprocket
    ) {
        changed |= crate::props::check(
            ui,
            "Rafter seat",
            &mut f.seat,
            tr("Seated on the wall plates and purlins it crosses"),
        )
        .changed();
    }
    changed
}

/// The Properties rows of a member: what it is, its section, grade,
/// slope, how its ends are held, its turnbuckle and mark, and the
/// section's properties a calculation takes. The undo label when
/// something changed.
/// The joist hangers of a timber beam b × h (m), one row each end:
/// none or a product that fits, its nailing and nail. True on a change.
fn hanger_rows(ui: &mut eframe::egui::Ui, f: &mut Framing, b: f64, h: f64) -> bool {
    use creabim_core::hanger::{self, HangerSpec, Nailing};
    let tr = crate::i18n::tr;
    let fits = hanger::fitting(b, h);
    let mut changed = false;
    for (end, title) in [(0, "Hanger at start"), (1, "Hanger at end")] {
        let now = f.hangers[end].clone();
        let name = |s: &Option<HangerSpec>| {
            s.as_ref().map_or_else(
                || tr("None").to_string(),
                |s| hanger::generic_name(&s.product),
            )
        };
        crate::props::Combo::new(title)
            .selected_text(name(&now))
            .show_ui(ui, |ui| {
                if ui.selectable_label(now.is_none(), tr("None")).clicked() && now.is_some() {
                    f.hangers[end] = None;
                    changed = true;
                }
                if fits.is_empty() {
                    ui.label(tr("No hanger in the catalogue fits this section"));
                }
                for (_, p) in &fits {
                    let on = now.as_ref().is_some_and(|s| s.product == p.name);
                    if ui
                        .selectable_label(on, hanger::generic_name(&p.name))
                        .clicked()
                        && !on
                    {
                        let mut s = hanger::suggest(b, h).unwrap_or(HangerSpec {
                            product: p.name.clone(),
                            nailing: Nailing::Full,
                            nail: String::new(),
                        });
                        s.product = p.name.clone();
                        if p.pattern(s.nailing).is_none() {
                            s.nailing = if p.full.is_some() {
                                Nailing::Full
                            } else {
                                Nailing::Partial
                            };
                        }
                        f.hangers[end] = Some(s);
                        changed = true;
                    }
                }
            });
        let Some(spec) = f.hangers[end].as_mut() else {
            continue;
        };
        let product = hanger::product(&spec.product).map(|x| x.1);
        let nailings = [
            (
                Nailing::Full,
                "Full nailing",
                "Every hole nailed (ETA-06/0270)",
            ),
            (
                Nailing::Partial,
                "Partial nailing",
                "The holes the ETA marks for partial nailing",
            ),
        ];
        let before = spec.nailing;
        if product.is_some_and(|p| p.full.is_some() && p.partial.is_some())
            && crate::props::choice(ui, "Nailing", &mut spec.nailing, &nailings)
            && spec.nailing != before
        {
            changed = true;
        }
        crate::props::Combo::new("Nails")
            .selected_text(hanger::nail_name(&spec.nail))
            .show_ui(ui, |ui| {
                for (k, _) in hanger::nails() {
                    if ui
                        .selectable_label(spec.nail == k, hanger::nail_name(&k))
                        .clicked()
                        && spec.nail != k
                    {
                        spec.nail = k.clone();
                        changed = true;
                    }
                }
            });
        if let Some(p) = product {
            if let Some(q) = p.pattern(spec.nailing) {
                crate::props::note(
                    ui,
                    format!(
                        "{} {} + {} ks, {} kg",
                        tr("Nails into the header and the joist:"),
                        q.nh,
                        q.nj,
                        format!("{:.2}", p.mass).replace('.', ",")
                    ),
                );
            }
        }
        for w in hanger::nail_fit(spec, 1.0, b) {
            crate::props::note(ui, w);
        }
    }
    changed
}

/// A truss's sections as typed, b and h in m: the bottom chord's, the top
/// chord's and the webs'.
fn truss_sections(f: &Framing) -> Option<[(f64, f64); 3]> {
    let t = f.truss.as_ref()?;
    let of = |s: &str| framing::section(s).map(|s| (s.b, s.h));
    let bottom = of(&f.section)?;
    Some([
        bottom,
        of(&t.top).unwrap_or(bottom),
        of(&t.web).unwrap_or((bottom.0, 0.1)),
    ])
}

/// The members of a truss set by hand: one picked from the list, its
/// section and ends typed, taken away, another added.
fn truss_member_rows(ui: &mut eframe::egui::Ui, t: &mut creabim_core::truss::Truss) -> bool {
    use eframe::egui::{DragValue, Id};
    let tr = crate::i18n::tr;
    let num = |v: f64| crate::i18n::num(v, 2);
    let key = Id::new("truss.member");
    let n = t.own.as_ref().map_or(0, |o| o.len());
    let mut at = ui
        .data(|d| d.get_temp::<usize>(key))
        .unwrap_or(0)
        .min(n.saturating_sub(1));
    let mut changed = false;
    crate::props::note(
        ui,
        crate::i18n::t("{} members set by hand: drag their ends in a section, an elevation or 3D, or type them here.")
            .replace("{}", &n.to_string()),
    );
    let name = |i: usize, m: &creabim_core::truss::OwnMember| {
        format!(
            "{} {}: {} – {} m",
            i + 1,
            tr(if m.chord { "Chord" } else { "Web" }),
            num(m.a.x.min(m.b.x)),
            num(m.a.x.max(m.b.x))
        )
    };
    let own = t.own.get_or_insert_with(Vec::new);
    crate::props::Combo::new("Truss member")
        .selected_text(own.get(at).map_or(String::new(), |m| name(at, m)))
        .show_ui(ui, |ui| {
            for (i, m) in own.iter().enumerate() {
                if ui.selectable_label(i == at, name(i, m)).clicked() {
                    at = i;
                }
            }
        });
    let mut gone = false;
    if let Some(m) = own.get_mut(at) {
        let mut typed =
            |ui: &mut eframe::egui::Ui, label: &str, v: &mut f64, k: f64, unit: &str| {
                let mut x = *v * k;
                let (lo, places) = if k > 1.0 { (5.0, 0) } else { (-50.0, 3) };
                let done = crate::props::row(ui, label, |ui| {
                    crate::props::fill(
                        ui,
                        DragValue::new(&mut x)
                            .range(lo..=1000.0)
                            .max_decimals(places)
                            .speed(if k > 1.0 { 1.0 } else { 0.01 })
                            .suffix(unit),
                    )
                    .changed()
                });
                if done {
                    *v = x / k;
                }
                changed |= done;
            };
        typed(ui, "Member width", &mut m.width, 1000.0, " mm");
        typed(ui, "Member height", &mut m.height, 1000.0, " mm");
        typed(ui, "Start: along", &mut m.a.x, 1.0, " m");
        typed(ui, "Start: height", &mut m.a.y, 1.0, " m");
        typed(ui, "End: along", &mut m.b.x, 1.0, " m");
        typed(ui, "End: height", &mut m.b.y, 1.0, " m");
        crate::props::row(ui, "Length", |ui| {
            ui.label(format!("{} m", crate::i18n::num(m.length(), 3)))
        });
        gone = n > 1 && crate::props::action(ui, "", "Remove the member", "", true).clicked();
    }
    if gone {
        own.remove(at);
        at = at.min(own.len().saturating_sub(1));
        changed = true;
    }
    if crate::props::action(
        ui,
        "",
        "Add a member",
        "A web upright in the widest gap; then drag its ends",
        true,
    )
    .clicked()
    {
        t.add_member();
        at = t.own.as_ref().map_or(0, |o| o.len().saturating_sub(1));
        changed = true;
    }
    ui.data_mut(|d| d.insert_temp(key, at));
    changed
}

pub fn properties(
    ui: &mut eframe::egui::Ui,
    f: &mut Framing,
    slope: Option<&mut f64>,
    standing: Option<&creabim_core::baseplate::Foot>,
) -> &'static str {
    use creabim_core::framing::EndFix;
    let mut label = "";
    let tr = crate::i18n::tr;
    let before = truss_sections(f);
    crate::props::Combo::new("Member")
        .selected_text(tr(f.role.label()))
        .show_ui(ui, |ui| {
            let roles: &[Role] = if f.role.is_timber() {
                &Role::TIMBER
            } else {
                &Role::STEEL
            };
            for r in roles {
                if ui.selectable_label(f.role == *r, tr(r.label())).clicked() && f.role != *r {
                    switch_role(f, *r);
                    label = "Member";
                }
            }
        });
    crate::props::Combo::new("Cross-section")
        .selected_text(f.section.clone())
        .show_ui(ui, |ui| {
            for n in framing::section_names(f.role) {
                if ui.selectable_label(f.section == n, &n).clicked() && f.section != n {
                    f.section = n;
                    fit_tie_grade(f);
                    label = "Member section";
                }
            }
        });
    if f.role.is_timber() {
        // b/h as the structural drawing gives it
        let (mut b, mut h) = framing::section(&f.section).map_or((0.1, 0.16), |s| (s.b, s.h));
        let row = |ui: &mut eframe::egui::Ui, t: &str, v: &mut f64| {
            crate::props::row(ui, t, |ui| {
                crate::props::fill(ui, crate::units::drag(v).range(0.02..=1.0)).changed()
            })
        };
        if row(ui, "b", &mut b) | row(ui, "h", &mut h) {
            f.section = framing::timber_sections()
                .into_iter()
                .find(|k| (k.b - b).abs() < 5e-4 && (k.h - h).abs() < 5e-4)
                .map_or_else(
                    || format!("{:.0}/{:.0}", b * 1000.0, h * 1000.0),
                    |k| k.name,
                );
            label = "Member section";
        }
    }
    let timber = f.role.is_timber();
    crate::props::Combo::new("Grade")
        .selected_text(if timber {
            timber_grade_label(&f.grade)
        } else {
            f.grade.clone()
        })
        .show_ui(ui, |ui| {
            let mut pick = |ui: &mut eframe::egui::Ui, g: &str| {
                if ui.selectable_label(f.grade == g, g).clicked() && f.grade != g {
                    f.grade = g.to_string();
                    label = "Member grade";
                }
            };
            if timber {
                for (title, _, grades) in TIMBER_GROUPS {
                    ui.label(eframe::egui::RichText::new(crate::i18n::t(title)).strong());
                    for g in grades {
                        pick(ui, g);
                    }
                }
            } else if f.role == Role::TieRod {
                for g in tie_grades(&f.section.clone()) {
                    pick(ui, g);
                }
            } else {
                for g in STEEL_GRADES {
                    pick(ui, g);
                }
            }
        });
    let beam = slope.is_some();
    if let Some(a) = slope {
        if crate::props::row(ui, "Pitch", |ui| {
            crate::props::fill(
                ui,
                eframe::egui::DragValue::new(a)
                    .speed(0.5)
                    .range(-80.0..=80.0)
                    .suffix("°"),
            )
            .changed()
        }) {
            label = "Member slope";
        }
    }
    // how a timber beam's ends are cut (George 2026-11-27)
    if beam && f.role.is_timber() && end_cuts(ui, f) {
        label = "Member end cuts";
    }
    // a collar tie's bolt through each rafter it clamps, a washer and a
    // nut each side (George 2026-11-27)
    if f.role == Role::Collar {
        let now = f.bolt;
        let name =
            |t: Option<u32>| t.map_or_else(|| tr("No bolts").to_string(), |t| format!("M{t}"));
        crate::props::Combo::new("Bolts")
            .selected_text(name(now))
            .show_ui(ui, |ui| {
                let all = std::iter::once(None).chain(
                    creabim_core::framing::BOLT_PARTS
                        .iter()
                        .map(|p| Some(p.thread)),
                );
                for t in all {
                    if ui.selectable_label(now == t, name(t)).clicked() && now != t {
                        f.bolt = t;
                        label = "Collar tie bolts";
                    }
                }
            });
    }
    // a prefabricated roof truss (George 2026-12-06)
    if f.role == Role::Truss {
        use creabim_core::truss::{Truss, TrussKind};
        let tr_ = f.truss.get_or_insert_with(Truss::default);
        crate::props::Combo::new("Truss")
            .selected_text(tr(tr_.kind.label()))
            .show_ui(ui, |ui| {
                for k in TrussKind::ALL {
                    if ui.selectable_label(tr_.kind == k, tr(k.label())).clicked() && tr_.kind != k
                    {
                        tr_.kind = k;
                        label = "Roof truss";
                    }
                }
            });
        let mut plies = tr_.plies.max(1) as u32;
        if crate::props::row(ui, "Plies", |ui| {
            crate::props::fill(ui, eframe::egui::DragValue::new(&mut plies).range(1..=4)).changed()
        }) {
            tr_.plies = plies as u8;
            label = "Roof truss";
        }
        let text = |ui: &mut eframe::egui::Ui, name: &str, v: &mut String, hint: &str| {
            crate::props::row(ui, name, |ui| {
                crate::props::fill(
                    ui,
                    eframe::egui::TextEdit::singleline(v).hint_text(tr(hint)),
                )
                .changed()
            })
        };
        if text(
            ui,
            "Top chord b/h (mm)",
            &mut tr_.top,
            "as the bottom chord",
        ) | text(ui, "Webs b/h (mm)", &mut tr_.web, "45/75")
        {
            label = "Roof truss";
        }
        let mut kg = tr_.mass.unwrap_or(0.0);
        if crate::props::row(ui, "Maker's weight", |ui| {
            crate::props::fill(
                ui,
                eframe::egui::DragValue::new(&mut kg)
                    .range(0.0..=2000.0)
                    .speed(0.5)
                    .suffix(" kg"),
            )
            .on_hover_text(tr(
                "0: worked out from the members' timber and the nail plates",
            ))
            .changed()
        }) {
            tr_.mass = (kg > 0.0).then_some(kg);
            label = "Roof truss";
        }
        if crate::props::check(
            ui,
            "Inner supports",
            &mut tr_.inner_supports,
            tr("The bearing walls under it between its outer supports carry it too"),
        )
        .changed()
        {
            label = "Roof truss";
        }
        let now = truss_sections(f);
        if let Some(t) = f.truss.as_mut().filter(|t| t.own.is_some()) {
            if let (Some(was), Some(now)) = (before, now) {
                if was != now {
                    t.resize(was, now);
                }
            }
            if truss_member_rows(ui, t) {
                label = "Truss members";
            }
        }
    }
    // a joist hanger at each end that butts into a timber beam (George
    // 2026-12-19): the sizes that fit this section, as the ETA lists them
    if beam && f.role.is_timber() && f.role != Role::Truss {
        if let Some(sec) = framing::section(&f.section) {
            if hanger_rows(ui, f, sec.b, sec.h) {
                label = "Joist hanger";
            }
        }
    }
    let ends = [
        (EndFix::Pinned, "Pinned", "A hinge: held, free to turn"),
        (EndFix::Fixed, "Fixed", "Held against turning too"),
        (EndFix::Free, "Free", "A cantilever's free end"),
    ];
    // a steel column's foot may go by its base plate (George 2026-12-21)
    let foot = [
        ends[0],
        ends[1],
        ends[2],
        (
            EndFix::Base,
            "By base plate",
            "As stiff as its base plate and anchors make it (STN EN 1993-1-8, 6.3.4, 5.2.2.5): rigid is fixed, else a spring; anchors on the axis a hinge",
        ),
    ];
    let column = f.role == Role::SteelColumn;
    let mut changed = false;
    if column {
        // a column's foot and head; four ways for the foot in a list (the
        // segments would cut their words)
        crate::props::Combo::new("Foot support")
            .selected_text(tr(foot
                .iter()
                .find(|o| o.0 == f.ends[0])
                .map_or("", |o| o.1)))
            .show_ui(ui, |ui| {
                for (v, text, tip) in foot {
                    if ui
                        .selectable_label(f.ends[0] == v, tr(text))
                        .on_hover_text(tr(tip))
                        .clicked()
                        && f.ends[0] != v
                    {
                        f.ends[0] = v;
                        changed = true;
                    }
                }
            });
        changed |= crate::props::choice(ui, "Head support", &mut f.ends[1], &ends);
    } else {
        changed |= crate::props::choice(ui, "Start support", &mut f.ends[0], &ends)
            | crate::props::choice(ui, "End support", &mut f.ends[1], &ends);
    }
    if changed {
        if column
            && f.ends[0] == EndFix::Base
            && f.base.is_none()
            && standing.is_none_or(|p| p.plate.is_none())
        {
            f.no_plate = false;
            let (h, b) = framing::section(&f.section)
                .map_or((100.0, 100.0), |s| (s.h * 1000.0, s.b * 1000.0));
            f.base = Some(creabim_core::baseplate::BasePlate::for_section(h, b));
        }
        label = "Member supports";
    }
    if column && base_plate_rows(ui, f, standing) {
        label = "Base plate";
    }
    if f.role == Role::BracingRod
        && crate::props::check(
            ui,
            "Turnbuckle",
            &mut f.turnbuckle,
            tr("A turnbuckle to DIN 1478 at its middle"),
        )
        .changed()
    {
        label = "Turnbuckle";
    }
    // a tie rod's couplers and what its system needs (George 2026-12-19)
    if f.role == Role::TieRod {
        let mut n = f.couplers as u32;
        if crate::props::row(ui, "Couplers", |ui| {
            crate::props::fill(ui, eframe::egui::DragValue::new(&mut n).range(0..=9)).changed()
        }) {
            f.couplers = n as u8;
            label = "Tie rod couplers";
        }
        if let Some(t) = framing::tie_rod(&f.section) {
            let num = |v: f64, p: usize| crate::i18n::num(v, p);
            crate::props::row(ui, "Ft,Rd", |ui| {
                ui.label(
                    t.resistance(&f.grade)
                        .map_or_else(|| "—".to_string(), |r| format!("{} kN", num(r, 2))),
                )
                .on_hover_text(tr("Design tension resistance of the whole tension rod system (ETA, γM0 = 1,00, γM2 = 1,25)"));
            });
            crate::props::row(ui, "Gusset plate", |ui| {
                ui.label(format!(
                    "t ≥ {} mm, S355, q ≥ {} mm, r ≥ {} mm",
                    num(t.plate_t, 0),
                    num(t.q355, 1),
                    num(t.r, 1)
                ))
                .on_hover_text(tr("The least gusset plate the fork end takes: thickness, width round the pin and edge past the pin's centre"));
            });
            crate::props::row(ui, "Shortest length", |ui| {
                ui.label(format!("{} m", num(t.min_length(f.couplers), 3)))
                    .on_hover_text(tr("Pin to pin: the fork ends screwed fully in, each piece of rod its two threads long"));
            });
        }
    }
    let mut mark = f.mark.clone().unwrap_or_default();
    if crate::props::row(ui, "Position mark", |ui| {
        crate::props::fill(
            ui,
            eframe::egui::TextEdit::singleline(&mut mark).hint_text(tr("numbered")),
        )
        .changed()
    }) {
        f.mark = (!mark.trim().is_empty()).then(|| mark.trim().to_string());
        label = "Member mark";
    }
    if let Some(s) = framing::section(&f.section) {
        let cm = |v: f64, k: f64| format!("{:.2}", v * k).replace('.', ",");
        let mut t = format!(
            "A = {} cm², Iy = {} cm⁴, Iz = {} cm⁴, Wy = {} cm³, Wz = {} cm³",
            cm(s.area, 1e4),
            cm(s.iy, 1e8),
            cm(s.iz, 1e8),
            cm(s.wy, 1e6),
            cm(s.wz, 1e6)
        );
        if let Some(m) = s.mass {
            t += &format!(", {} kg/m", cm(m, 1.0));
        }
        t += &format!(" ({})", s.source);
        crate::props::note(ui, t);
    }
    label
}

/// A steel column's base plate and anchors (George 2026-12-21): what
/// the steel frame's check of the foot needs. A steel plate drawn under
/// the foot as a slab gives its sizes and steel (George 2026-12-22).
fn base_plate_rows(
    ui: &mut eframe::egui::Ui,
    f: &mut Framing,
    foot: Option<&creabim_core::baseplate::Foot>,
) -> bool {
    use creabim_core::baseplate::{AnchorEnd, AnchorLayout, BasePlate};
    use eframe::egui::{DragValue, TextEdit};
    let tr = crate::i18n::tr;
    let mut changed = false;
    let usual = |f: &Framing| {
        let (h, b) =
            framing::section(&f.section).map_or((100.0, 100.0), |s| (s.h * 1000.0, s.b * 1000.0));
        BasePlate::for_section(h, b)
    };
    // the plate as checked: the column's own, or the one drawn under it
    let mut plate = foot
        .and_then(|p| p.plate.clone())
        .filter(|_| !f.no_plate)
        .or_else(|| f.base.clone());
    let drawn = foot.and_then(|p| p.drawn.as_ref());
    let mut on = plate.is_some();
    if crate::props::check(ui, "Base plate", &mut on, tr("with anchors"))
        .on_hover_text(tr(
            "A base plate with anchor bolts under the foot (STN EN 1993-1-8)",
        ))
        .changed()
    {
        // off for a drawn plate too; on again it is the drawn one
        f.no_plate = !on && matches!(drawn, Some(Ok(_)));
        f.base = (on && !matches!(drawn, Some(Ok(_)))).then(|| usual(f));
        return true;
    }
    if let Some(Err((name, why))) = drawn {
        crate::props::note(ui, refusal(name, why));
    }
    let Some(p) = plate.as_mut() else {
        return changed;
    };
    if let Some(Ok(d)) = drawn {
        let n = |v: f64| format!("{v:.0}");
        changed |= crate::props::check(ui, "Plate sizes", &mut p.drawn, tr("from the drawn plate"))
            .on_hover_text(tr("Length, width, thickness and steel follow the steel slab drawn under the foot; off: typed here"))
            .changed();
        crate::props::note(
            ui,
            format!(
                "{} „{}“: {} × {} × {} mm",
                tr("Drawn plate"),
                d.name,
                n(d.l),
                n(d.b),
                n(d.t)
            ),
        );
        if p.drawn && f.base.is_none() {
            crate::props::note(
                ui,
                tr("Check the anchors, the weld, the grout and the concrete: they are the program's usual values until you change them."),
            );
        }
    }
    // the drawn plate's sizes are changed on the plate
    let follows = p.drawn && matches!(drawn, Some(Ok(_)));
    let grade_drawn = follows && matches!(drawn, Some(Ok(d)) if d.grade.is_some());
    let mm = |ui: &mut eframe::egui::Ui, label: &str, v: &mut f64, tip: &str| -> bool {
        crate::props::row(ui, label, |ui| {
            crate::props::fill(
                ui,
                DragValue::new(v)
                    .range(0.0..=5000.0)
                    .speed(1.0)
                    .suffix(" mm"),
            )
            .on_hover_text(tr(tip))
            .changed()
        })
    };
    let text = |ui: &mut eframe::egui::Ui, label: &str, v: &mut String, tip: &str| -> bool {
        crate::props::row(ui, label, |ui| {
            crate::props::fill(ui, TextEdit::singleline(v))
                .on_hover_text(tr(tip))
                .changed()
        })
    };
    ui.add_enabled_ui(!follows, |ui| {
        changed |= mm(ui, "Plate length", &mut p.l, "Along the section's height h");
        changed |= mm(
            ui,
            "Plate width",
            &mut p.b,
            "Across, along the flanges' width b",
        );
        changed |= mm(ui, "Plate thickness", &mut p.t, "tp");
    });
    ui.add_enabled_ui(!grade_drawn, |ui| {
        changed |= text(ui, "Plate steel", &mut p.grade, "S235, S355");
    });
    crate::props::Combo::new("Anchors")
        .selected_text(tr(p.layout.label()))
        .show_ui(ui, |ui| {
            for l in AnchorLayout::ALL {
                if ui.selectable_label(p.layout == l, tr(l.label())).clicked() && p.layout != l {
                    p.layout = l;
                    changed = true;
                }
            }
        });
    changed |= text(ui, "Anchor size", &mut p.size, "M12, M16, M20, M24");
    changed |= text(ui, "Anchor class", &mut p.class, "4.6, 5.6, 8.8");
    changed |= mm(
        ui,
        "Anchors ex",
        &mut p.ex,
        "ex: the bolts' axes from the plate's ends along its length",
    );
    changed |= mm(
        ui,
        "Anchors e",
        &mut p.e,
        "e: the bolts' axes from the plate's sides along its width",
    );
    crate::props::Combo::new("Anchorage")
        .selected_text(tr(p.end.label()))
        .show_ui(ui, |ui| {
            for a in AnchorEnd::ALL {
                if ui.selectable_label(p.end == a, tr(a.label())).clicked() && p.end != a {
                    p.end = a;
                    changed = true;
                }
            }
        });
    changed |= crate::props::check(ui, "Holes", &mut p.oversized, tr("oversized"))
        .on_hover_text(tr(
            "Holes larger than normal: the anchors take no shear (6.2.2(5))",
        ))
        .changed();
    changed |= mm(
        ui,
        "Weld a",
        &mut p.weld_a,
        "The fillet weld of the column to the plate",
    );
    changed |= mm(
        ui,
        "Grout",
        &mut p.grout,
        "The grout (sand-cement mortar) under the plate",
    );
    changed |= text(ui, "Foundation concrete", &mut p.concrete, "C20/25");
    changed |= mm(
        ui,
        "Foundation length",
        &mut p.found_l,
        "The foundation round the plate along its length; 0: as the plate",
    );
    changed |= mm(
        ui,
        "Foundation width",
        &mut p.found_b,
        "The foundation round the plate across; 0: as the plate",
    );
    changed |= mm(ui, "Foundation depth", &mut p.found_h, "The foundation's depth under the plate: how far the pressure spreads (STN EN 1992-1-1 6.7)");
    changed |= mm(
        ui,
        "Cast into a slab",
        &mut p.encased,
        "The plate cast into a concrete floor slab this thick; 0: not cast in",
    );
    crate::props::note(ui, p.describe());
    if changed {
        f.base = plate;
    }
    changed
}

/// Why the steel plate `name` drawn under a foot is not its base plate.
fn refusal(name: &str, why: &creabim_core::baseplate::Refusal) -> String {
    use creabim_core::baseplate::{Refusal, MAX_T};
    let tr = crate::i18n::tr;
    let mm = |v: f64| format!("{:.0} mm", v * 1000.0);
    let why = match why {
        Refusal::NotRectangle => tr("it is not a rectangle"),
        Refusal::Sloped => tr("it slopes"),
        Refusal::Turned => tr("it is turned against the column's section"),
        Refusal::TooThick => format!("{} {}", tr("it is thicker than"), mm(MAX_T)),
        Refusal::TooSmall => tr("it does not cover the column's whole section"),
        Refusal::OffCentre(d) => format!(
            "{} {}",
            tr("move it under the column's middle, it is off by"),
            mm(*d)
        ),
        Refusal::Shared(n) => format!("{} {n}", tr("the columns standing on it:")),
        Refusal::Apart(d) if *d > 0.0 => format!("{} {}", tr("it lies under the foot by"), mm(*d)),
        Refusal::Apart(d) => format!("{} {}", tr("it lies over the foot by"), mm(-d)),
    };
    format!(
        "{} „{name}“ {}: {why}.",
        tr("Drawn plate"),
        tr("is not taken as the base plate")
    )
}

#[cfg(test)]
mod tests {
    /// George's project with a timber roof and a steel carport drawn in,
    /// for a look in the app: `CREABIM_FRAMING_IN=<.creabim>
    /// CREABIM_FRAMING_OUT=<.creabim> cargo test -p creabim-app
    /// framing_shot -- --ignored --nocapture`.
    /// A timber floor with joists hung on a timber beam by joist hangers
    /// (George 2026-12-19), for a look in the app:
    /// `CREABIM_HANGER_OUT=<.creabim> CREABIM_ROOF_TSV=<statika-parametre.tsv>
    /// cargo test -p creabim-app hanger_shot -- --ignored`.
    #[test]
    #[ignore]
    fn hanger_shot() {
        use creabim_core::framing::{Framing, Role};
        use creabim_core::members::Beam;
        use creabim_core::{Document, Element, ElementKind, Level, Slab, Transaction, View, Wall};
        use glam::DVec2;
        let Ok(o) = std::env::var("CREABIM_HANGER_OUT") else {
            return;
        };
        let tables = std::env::var("CREABIM_ROOF_TSV")
            .ok()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|s| creabim_core::fireparams::parse(&s))
            .unwrap_or_default();
        let mut doc = Document::new();
        let l1 = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l2 = Element::new(
            "Podkrovie",
            ElementKind::Level(Level {
                elevation: 3.0,
                height: 3.0,
            }),
        );
        let (a, b) = (l1.id, l2.id);
        let info = creabim_core::ProjectInfo {
            name: "Trámový strop".into(),
            fire_params: tables,
            ..Default::default()
        };
        let mut tx = Transaction::new("t")
            .insert(Element::new("Projekt", ElementKind::Project(info)))
            .insert(l1)
            .insert(l2);
        let (x1, y1) = (6.0, 5.0);
        for (p, q) in [
            (DVec2::new(0.0, 0.0), DVec2::new(x1, 0.0)),
            (DVec2::new(x1, 0.0), DVec2::new(x1, y1)),
            (DVec2::new(x1, y1), DVec2::new(0.0, y1)),
            (DVec2::new(0.0, y1), DVec2::new(0.0, 0.0)),
        ] {
            let mut w = Wall::new(a, p, q, 0.3, 2.77);
            w.bearing = Some(true);
            tx = tx.insert(Element::new("Stena", ElementKind::Wall(w)));
        }
        let beam = |name: &str, p: DVec2, q: DVec2, w: f64, h: f64| {
            let mut bm = Beam::new(a, p, q);
            bm.width = w;
            bm.depth = h;
            bm.top_offset = 0.03;
            let mut f = Framing::new(Role::Joist);
            f.section = format!("{:.0}/{:.0}", w * 1000.0, h * 1000.0);
            bm.framing = Some(f);
            Element::new(name, ElementKind::Beam(bm))
        };
        // the beam across the middle, on the side walls
        let ym = 2.5;
        tx = tx.insert(beam(
            "Prievlak",
            DVec2::new(0.0, ym),
            DVec2::new(x1, ym),
            0.16,
            0.24,
        ));
        // joists at 625 mm, butting into it from both sides
        let mut x = 0.15 + 0.625;
        while x < x1 - 0.3 {
            tx = tx.insert(beam(
                "Trám",
                DVec2::new(x, ym + 0.08),
                DVec2::new(x, y1),
                0.1,
                0.2,
            ));
            tx = tx.insert(beam(
                "Trám",
                DVec2::new(x, 0.0),
                DVec2::new(x, ym - 0.08),
                0.1,
                0.2,
            ));
            x += 0.625;
        }
        let mut sl = Slab::new(
            b,
            vec![
                DVec2::new(0.0, 0.0),
                DVec2::new(x1, 0.0),
                DVec2::new(x1, y1),
                DVec2::new(0.0, y1),
            ],
            0.03,
        );
        sl.kind = Some(creabim_core::SlabKind::Floor);
        tx = tx.insert(Element::new("Podlaha", ElementKind::Slab(sl)));
        let mut plan = View::plan(a);
        plan.scale = 50.0;
        plan.browser_order = Some(0);
        if let creabim_core::ViewKind::Plan { cut_height, .. } = &mut plan.kind {
            *cut_height = 2.9;
        }
        tx = tx.insert(Element::new("Pôdorys stropu", ElementKind::View(plan)));
        let mut axo = View::axonometric(225.0, 35.0);
        axo.browser_order = Some(1);
        tx = tx.insert(Element::new("3D", ElementKind::View(axo)));
        doc.commit(tx).unwrap();
        // a hanger on every end that butts into the beam
        let model = doc.model();
        let mut tx = Transaction::new("papuče");
        let mut by: std::collections::BTreeMap<_, Vec<usize>> = Default::default();
        for (id, end, _) in creabim_services::hangercheck::ends_to_hang(model) {
            by.entry(id).or_default().push(end);
        }
        for (id, ends) in by {
            let before = model.get(id).unwrap().clone();
            let mut after = before.clone();
            if let ElementKind::Beam(bm) = &mut after.kind {
                let (w, h) = (bm.width, bm.depth);
                let f = bm.framing.as_mut().unwrap();
                for e in ends {
                    f.hangers[e] = creabim_core::hanger::suggest(w, h);
                }
            }
            tx = tx.replace(before, after);
        }
        doc.commit(tx).unwrap();
        println!(
            "hangers {}",
            creabim_core::hanger::hangers(doc.model()).len()
        );
        creabim_store::save(&o, &doc).unwrap();
    }

    #[test]
    #[ignore]
    fn framing_shot() {
        use creabim_core::{ElementKind, ViewKind};
        let (Ok(i), Ok(o)) = (
            std::env::var("CREABIM_FRAMING_IN"),
            std::env::var("CREABIM_FRAMING_OUT"),
        ) else {
            return;
        };
        crate::i18n::set_lang(crate::i18n::Lang::Sk);
        let mut doc = creabim_store::load(&i).unwrap();
        let m = doc.model();
        for (e, l) in m.levels() {
            println!(
                "level {} {:.3} h {:.3} {:?}",
                e.name, l.elevation, l.height, e.id
            );
        }
        for e in m.iter() {
            if let ElementKind::View(v) = &e.kind {
                if let ViewKind::Plan { level, .. } = v.kind {
                    println!(
                        "plan {:?} on {:?} structural {}",
                        e.name, level, v.structural
                    );
                }
            }
            if let ElementKind::Roof(r) = &e.kind {
                println!(
                    "roof {:?} level {:?} pitch {} base {:.3} peak {:.3} bbox {:?}",
                    e.name,
                    r.level,
                    r.pitch,
                    r.base(m),
                    r.peak(),
                    r.eave_outline()
                );
            }
        }
        let mut lo = glam::DVec2::splat(1e9);
        let mut hi = glam::DVec2::splat(-1e9);
        for e in m.iter() {
            if let ElementKind::Wall(w) = &e.kind {
                if m.get(w.level).is_some_and(|l| l.name == "1. NP") {
                    for p in [w.start, w.end] {
                        lo = lo.min(p);
                        hi = hi.max(p);
                    }
                    println!(
                        "wall t {:.3} top {:?}",
                        w.thickness,
                        crate::app::framingui::tests::wall_top(m, w)
                    );
                }
            }
            if let ElementKind::Roof(r) = &e.kind {
                println!(
                    "shape {:?} slopes {:?}",
                    r.effective_shape(),
                    (0..r.eave_outline().len())
                        .map(|i| r.slope(i))
                        .collect::<Vec<_>>()
                );
            }
        }
        println!("walls {lo:?} {hi:?}");
        let roof = m
            .levels()
            .find(|(e, _)| e.name == "Strecha")
            .map(|(e, _)| e.id)
            .unwrap();
        let ground = m
            .levels()
            .find(|(e, _)| e.name == "1. NP")
            .map(|(e, _)| e.id)
            .unwrap();
        let mut ids = build(doc.model(), roof, ground);
        // the statik's krov drawing: the roof level seen from over the
        // ridge, the roof covering left out
        let mut kv = creabim_core::View::plan(roof);
        kv.kind = ViewKind::Plan {
            level: roof,
            cut_height: 3.5,
        };
        kv.scale = 50.0;
        kv.structural = true;
        kv.hidden.set_category(creabim_core::Category::Roofs, true);
        ids.insert(
            0,
            creabim_core::Element::new("Výkres krovu", ElementKind::View(kv)),
        );
        // sections through the roof across two rafter pairs, the cuts
        // seen from the side
        let yp = 0.23 + 2.6;
        for (name, a, b, depth) in [
            ("Rez krovu A", (6.5, 13.0), (6.5, -1.0), 0.45),
            ("Rez krovu B", (7.4, 13.0), (7.4, -1.0), 0.45),
            // along the front purlin: its lap, the post, the knee braces
            ("Rez krovu C", (16.0, yp), (-1.0, yp), 0.3),
            // through a rafter: its seats on the plate and the purlin
            ("Rez krovu D", (7.725, 13.0), (7.725, -1.0), 0.2),
            // along a collar tie's bolt
            ("Rez krovu E", (16.0, 3.2522), (-1.0, 3.2522), 0.2),
        ] {
            let mut sv = creabim_core::View::plan(roof);
            sv.kind = ViewKind::Section {
                start: glam::DVec2::new(a.0, a.1),
                end: glam::DVec2::new(b.0, b.1),
                depth,
                cut: true,
            };
            sv.scale = 50.0;
            sv.structural = true;
            sv.hidden.set_category(creabim_core::Category::Roofs, true);
            ids.push(creabim_core::Element::new(name, ElementKind::View(sv)));
        }
        // the timber list grouped by cross-section, for the budget
        let mut sv = creabim_core::View::plan(roof);
        sv.kind = ViewKind::Schedule {
            category: creabim_core::ScheduleCategory::TimberList,
            by_type: true,
        };
        ids.push(creabim_core::Element::new(
            "Výkaz reziva podľa prierezu",
            ElementKind::View(sv),
        ));
        let mut tx = creabim_core::Transaction::new("framing");
        let mut probe = doc.model().clone();
        let mut ok = vec![];
        for e in ids {
            ok.push(e.id);
            tx = tx.insert(e);
        }
        tx.clone().apply(&mut probe).unwrap();
        for t in crate::planview::framing_tags(&probe, &ok) {
            tx = tx.insert(t);
        }
        // the roof's laths and counter-laths as George's list has them;
        // a chimney 30 mm off a rafter's side, to show the 50 mm check
        for e in doc.model().iter() {
            if let ElementKind::Roof(_) = &e.kind {
                let mut after = e.clone();
                if let ElementKind::Roof(r) = &mut after.kind {
                    r.battens = Some(creabim_core::Battens::default());
                }
                tx = tx.replace(e.clone(), after);
            }
        }
        tx = tx.insert(creabim_core::Element::new(
            "Komín",
            ElementKind::Part(creabim_core::Part::extrusion(
                ground,
                creabim_core::polygon::rectangle(
                    glam::DVec2::new(7.795, 2.0),
                    glam::DVec2::new(8.395, 2.6),
                ),
                0.0,
                9.0,
            )),
        ));
        // the 3D view's crop box off, the roof framing seen whole
        for e in doc.model().iter() {
            if let ElementKind::CropBox(_) = &e.kind {
                let mut after = e.clone();
                if let ElementKind::CropBox(a) = &mut after.kind {
                    a.enabled = false;
                }
                tx = tx.replace(e.clone(), after);
            }
        }
        doc.commit(tx).unwrap();
        // the rafter by the chimney named, to pick it for a shot
        let near = doc
            .model()
            .iter()
            .find(|e| creabim_core::framing::chimney_too_near(doc.model(), e).is_some());
        if let Some(e) = near {
            let mut after = e.clone();
            after.name = "Krokva pri komíne".into();
            let tx = creabim_core::Transaction::new("name").replace(e.clone(), after);
            doc.commit(tx).unwrap();
        }
        creabim_store::save(&o, &doc).unwrap();
        let t = creabim_geom::framing::timber_schedule(doc.model());
        for r in &t.rows {
            println!("{:?}", r.cells);
        }
        for r in &t.above_totals {
            println!("{r:?}");
        }
        println!("{:?}", t.totals);
        let s = creabim_geom::framing::steel_schedule(doc.model());
        for r in &s.rows {
            println!("{:?}", r.cells);
        }
        println!("{:?}", s.totals);
    }

    /// A timber hip roof's members over George's house (walls 14,675 ×
    /// 11,850, tops at +2,800, pitch 25°) and a steel carport beside it.
    fn build(
        m: &creabim_core::Model,
        roof: creabim_core::ElementId,
        ground: creabim_core::ElementId,
    ) -> Vec<creabim_core::Element> {
        use creabim_core::framing::{self, EndCut, Framing, Role};
        use creabim_core::members::{elevation, storey_height};
        use creabim_core::{Beam, Column, Element, ElementKind};
        use glam::{DVec2, DVec3};
        let mut out = vec![];
        let beam = |level, a: DVec3, b: DVec3, role: Role, sec: &str| {
            let top0 = elevation(m, level) + storey_height(m, level);
            let mut x = Beam::new(level, a.truncate(), b.truncate());
            x.top_offset = top0 - a.z;
            x.rise = [0.0, b.z - a.z];
            if (b.z - a.z).abs() > 1e-6 {
                x.up = super::up_of(&x);
            }
            let mut f = Framing::new(role);
            f.section = sec.into();
            let mut e = Element::new(crate::i18n::tr(role.label()), ElementKind::Beam(x));
            framing::apply(&mut e, f);
            e
        };
        let column = |level, p: DVec2, h: f64, base: f64, role: Role, sec: &str| {
            let mut c = Column::new(
                level,
                p,
                creabim_core::members::Profile::Rectangle {
                    width: 0.1,
                    depth: 0.1,
                },
            );
            c.height = Some(h);
            c.base_offset = base;
            let mut f = Framing::new(role);
            f.section = sec.into();
            let mut e = Element::new(crate::i18n::tr(role.label()), ElementKind::Column(c));
            framing::apply(&mut e, f);
            e
        };
        let v = |x: f64, y: f64, z: f64| DVec3::new(x, y, z);
        let t = 25f64.to_radians().tan();
        // wall plates on the walls' cores, tops at +2,950
        let (x0, y0, x1, y1) = (0.23, 0.23, 14.445, 11.62);
        let zp = 2.95;
        for (a, b) in [
            (v(x0, y0, zp), v(x1, y0, zp)),
            (v(x0, y1, zp), v(x1, y1, zp)),
            (v(x0, y0, zp), v(x0, y1, zp)),
            (v(x1, y0, zp), v(x1, y1, zp)),
        ] {
            out.push(beam(roof, a, b, Role::WallPlate, "150/150"));
        }
        // rafters 80/200 seated on the plates (George 2026-11-27): their
        // underside through the plates' inner top edge, 0,60 out past
        // them; the ridge over the middle
        let ym = (y0 + y1) / 2.0;
        let z0 = zp + 0.2 / 25f64.to_radians().cos() - 0.075 * t;
        let o = 0.6;
        let half = ym - y0;
        let zr = z0 + half * t;
        let (rx0, rx1) = (x0 + half, x1 - half);
        let mut x = rx0;
        while x <= rx1 + 1e-6 {
            out.push(beam(
                roof,
                v(x, y0 - o, z0 - o * t),
                v(x, ym, zr),
                Role::Rafter,
                "80/200",
            ));
            out.push(beam(
                roof,
                v(x, y1 + o, z0 - o * t),
                v(x, ym, zr),
                Role::Rafter,
                "80/200",
            ));
            x += 0.9;
        }
        // their ends cut as George sketched (2026-11-27): at the eaves
        // plumb and level, at the ridge the one from the front square
        // and running through, the one from the back fitted to it; one
        // pair for the other ways: square at the eaves, both plumb at
        // the ridge
        for e in out.iter_mut() {
            let ElementKind::Beam(b) = &mut e.kind else {
                continue;
            };
            let Some(f) = &mut b.framing else { continue };
            if f.role != Role::Rafter || (b.end.y - ym).abs() > 1e-6 {
                continue;
            }
            let other = (b.start.x - (rx0 + 0.9)).abs() < 1e-6;
            let front = b.start.y < ym;
            f.cuts = match (other, front) {
                (false, true) => [EndCut::PlumbLevel, EndCut::Square],
                (false, false) => [EndCut::PlumbLevel, EndCut::Fitted],
                (true, true) => [EndCut::Square, EndCut::Plumb],
                (true, false) => [EndCut::Plumb, EndCut::Plumb],
            };
        }
        // jack rafters up to the hips, both ends
        let mut d = 0.9;
        while d < half - 0.3 {
            for (xa, s) in [(x0 + d, 1.0), (x1 - d, -1.0)] {
                let _ = s;
                out.push(beam(
                    roof,
                    v(xa, y0 - o, z0 - o * t),
                    v(xa, y0 + d, z0 + d * t),
                    Role::Rafter,
                    "80/200",
                ));
                out.push(beam(
                    roof,
                    v(xa, y1 + o, z0 - o * t),
                    v(xa, y1 - d, z0 + d * t),
                    Role::Rafter,
                    "80/200",
                ));
            }
            for (ya, _) in [(y0 + d, 1.0), (y1 - d, -1.0)] {
                out.push(beam(
                    roof,
                    v(x0 - o, ya, z0 - o * t),
                    v(
                        x0 + d.min(ya - y0).min(y1 - ya),
                        ya,
                        z0 + d.min(ya - y0).min(y1 - ya) * t,
                    ),
                    Role::Rafter,
                    "80/200",
                ));
                out.push(beam(
                    roof,
                    v(x1 + o, ya, z0 - o * t),
                    v(
                        x1 - d.min(ya - y0).min(y1 - ya),
                        ya,
                        z0 + d.min(ya - y0).min(y1 - ya) * t,
                    ),
                    Role::Rafter,
                    "80/200",
                ));
            }
            d += 0.9;
        }
        // hip rafters from the corners to the ridge's ends, 45° in plan
        let th = 25f64.to_radians().tan() / 2f64.sqrt();
        let hz = |a: DVec2, b: DVec2| z0 + a.distance(b) * th;
        for (c, r) in [
            (DVec2::new(x0, y0), DVec2::new(rx0, ym)),
            (DVec2::new(x0, y1), DVec2::new(rx0, ym)),
            (DVec2::new(x1, y0), DVec2::new(rx1, ym)),
            (DVec2::new(x1, y1), DVec2::new(rx1, ym)),
        ] {
            let c = c + (c - r).normalize() * o * 2f64.sqrt();
            out.push(beam(
                roof,
                c.extend(z0 - o * t),
                r.extend(hz(c, r)),
                Role::HipRafter,
                "120/200",
            ));
        }
        // ridge purlin 150/250 under the rafters, its top where their
        // undersides meet
        out.push(beam(
            roof,
            v(rx0, ym, zr - 0.2 / 25f64.to_radians().cos()),
            v(rx1, ym, zr - 0.2 / 25f64.to_radians().cos()),
            Role::RidgePurlin,
            "150/250",
        ));
        // middle purlins 160/240 on posts 150/150, the rafters seated on
        // them; each purlin two pieces lapped over the middle post (2v),
        // the front one an oblique lap (d), the back one with slanted
        // shoulders (c); knee braces 100/100 either side of that post,
        // tenoned into it and into the purlin
        let xm = 7.34;
        for (yp, style) in [
            (y0 + 2.6, framing::LapStyle::Oblique),
            (y1 - 2.6, framing::LapStyle::SlantedShoulders),
        ] {
            let zt = z0 + 2.6 * t - 0.2 / 25f64.to_radians().cos() + 0.075 * t;
            let (_, whole) = style.faces(0.48, 0.24);
            let mut one = beam(
                roof,
                v(x0 + 2.6, yp, zt),
                v(xm + whole / 2.0, yp, zt),
                Role::Purlin,
                "160/240",
            );
            let mut two = beam(
                roof,
                v(xm - whole / 2.0, yp, zt),
                v(x1 - 2.6, yp, zt),
                Role::Purlin,
                "160/240",
            );
            for (e, k, upper) in [(&mut one, 1, false), (&mut two, 0, true)] {
                if let ElementKind::Beam(b) = &mut e.kind {
                    if let Some(f) = &mut b.framing {
                        f.cuts[k] = EndCut::Lap {
                            length: 0.0,
                            upper,
                            style,
                        };
                    }
                }
            }
            out.push(one);
            out.push(two);
            for xp in [x0 + 2.6, xm, x1 - 2.6] {
                let base = 0.0;
                out.push(column(
                    roof,
                    DVec2::new(xp, yp),
                    zt - 0.24 - 2.8 - base,
                    base,
                    Role::Post,
                    "150/150",
                ));
            }
            let zu = zt - 0.24;
            for s in [1.0, -1.0] {
                let xa = xm + s * 0.075;
                let mut kb = beam(
                    roof,
                    v(xa, yp, zu - 0.6),
                    v(xa + s * 0.6, yp, zu),
                    Role::KneeBrace,
                    "100/100",
                );
                if let ElementKind::Beam(b) = &mut kb.kind {
                    if let Some(f) = &mut b.framing {
                        f.cuts = [EndCut::Plumb, EndCut::Level];
                        f.tenons = [0.05, 0.05];
                    }
                }
                out.push(kb);
            }
        }
        // collar ties 50/200, a pair either side of a rafter, their ends
        // cut at the roof's pitch
        for xp in [rx0 + 0.9 * 2.0, rx0 + 0.9 * 3.0] {
            // their tops at the rafters' tops, 3 m in from the plates
            let zc = z0 + 3.0 * t;
            let mut c = beam(
                roof,
                v(xp, y0 + 3.0, zc),
                v(xp, y1 - 3.0, zc),
                Role::Collar,
                "50/200",
            );
            if let ElementKind::Beam(b) = &mut c.kind {
                if let Some(f) = &mut b.framing {
                    f.cuts = [EndCut::Angle(25.0); 2];
                }
            }
            let mut probe = m.clone();
            let mut tx = creabim_core::Transaction::new("probe");
            for e in &out {
                tx = tx.insert(e.clone());
            }
            tx.apply(&mut probe).unwrap();
            let (one, two) = super::pair(&probe, &c);
            out.push(one);
            out.push(two);
        }
        // a steel carport beside the house: RHS columns, sloped beams at
        // 4°, SHS purlins, crossed rods Ø 12 with turnbuckles
        let (cx0, cx1, cy0, cy1) = (17.0, 22.0, 0.0, 5.0);
        let (h0, s) = (2.6, 4f64.to_radians().tan());
        for xc in [cx0, (cx0 + cx1) / 2.0, cx1] {
            for (yc, h) in [(cy0, h0), (cy1, h0 - (cy1 - cy0) * s)] {
                out.push(column(
                    ground,
                    DVec2::new(xc, yc),
                    h - 0.14,
                    0.0,
                    Role::SteelColumn,
                    "RHS 80×50×3",
                ));
            }
            out.push(beam(
                ground,
                v(xc, cy0 - 0.3, h0 + 0.3 * s),
                v(xc, cy1 + 0.3, h0 - (cy1 - cy0 + 0.3) * s),
                Role::SteelBeam,
                "RHS 140×80×3",
            ));
        }
        let mut y = cy0;
        while y <= cy1 + 1e-6 {
            let z = h0 - (y - cy0) * s + 0.05;
            out.push(beam(
                ground,
                v(cx0 - 0.2, y, z),
                v(cx1 + 0.2, y, z),
                Role::SteelBeam,
                "SHS 50×50×3",
            ));
            y += 1.25;
        }
        for (a, b) in [(cx0, (cx0 + cx1) / 2.0), ((cx0 + cx1) / 2.0, cx1)] {
            for (p, q) in [(a, b), (b, a)] {
                out.push(beam(
                    ground,
                    v(p, cy1, 0.15),
                    v(q, cy1, h0 - (cy1 - cy0) * s - 0.2),
                    Role::BracingRod,
                    "Ø 12",
                ));
            }
        }
        out
    }

    pub fn wall_top(m: &creabim_core::Model, w: &creabim_core::Wall) -> f64 {
        m.level(w.level).map_or(0.0, |l| l.elevation) + w.base_offset + w.height
    }
}
