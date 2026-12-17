//! The Roof window tool (strešné okno, George 2026-12-16): a click on a
//! sloped roof face sets a window of the catalogue's series and size
//! there, its frame on the rafters' layer, the build-up cut round it and
//! lined (lower lining plumb, upper level). Only into a sloped roof; the
//! Properties show and check where it sits: the pitch, the makers'
//! installation heights, the rafters either side and the Uw requirement.
//!
//! The Rooflight tool (strešný svetlík, George 2026-12-16 "aj do plochej
//! strechy") sets the catalogue's rooflights the same way: on a flat or
//! low roof, on their kerb, the building opening cut and lined plumb.

use crate::planview::PlanState;
use creabim_core::roofwindow::{self, RoofWindow, Series};
use creabim_core::{Document, Element, ElementId, ElementKind, Model};
use eframe::egui;
use glam::DVec2;

/// What the Roof window tool sets next: a series, its size and glazing.
#[derive(Clone, Debug)]
pub struct RoofWindowDraft {
    pub series: String,
    pub size: String,
    pub glazing: String,
    /// With the insulating frame and collar.
    pub thermo: bool,
    /// The Rooflight tool's: rooflights on a kerb only.
    pub rooflight: bool,
    /// The Sun tunnel tool's: sun tunnels only.
    pub tunnel: bool,
}

impl Default for RoofWindowDraft {
    /// The one series whose glazing meets the project's Uw ≤ 0,60 (its
    /// four-pane glazing, 78 × 118 cm), so a new window passes the check.
    fn default() -> Self {
        let s = roofwindow::catalogue()
            .iter()
            .find(|s| {
                s.glazings
                    .iter()
                    .any(|g| g.uw.is_some_and(|u| u <= 0.6 + 1e-9))
            })
            .or(roofwindow::catalogue().first());
        let series = s.map(|s| s.id.clone()).unwrap_or_default();
        let size = s
            .and_then(|s| {
                s.sizes
                    .iter()
                    .find(|z| (z.w - 777.0).abs() < 5.0 && (z.h - 1181.0).abs() < 5.0)
                    .or(s.sizes.first())
            })
            .map(|z| z.code.clone())
            .unwrap_or_default();
        let glazing = s
            .and_then(|s| {
                s.glazings
                    .iter()
                    .filter(|g| g.uw.is_some())
                    .min_by(|a, b| a.uw.unwrap_or(9.0).total_cmp(&b.uw.unwrap_or(9.0)))
            })
            .map(|g| g.code.clone())
            .unwrap_or_default();
        Self {
            series,
            size,
            glazing,
            thermo: false,
            rooflight: false,
            tunnel: false,
        }
    }
}

impl RoofWindowDraft {
    /// The Rooflight tool's: a fixed rooflight with flat glazing, its
    /// best glazing, 120 × 120 cm (the size the maker states Urc for).
    pub fn rooflight() -> Self {
        let s = roofwindow::catalogue()
            .iter()
            .find(|s| s.kind == roofwindow::Kind::Flat)
            .or(roofwindow::catalogue().iter().find(|s| s.kind.on_kerb()));
        let series = s.map(|s| s.id.clone()).unwrap_or_default();
        let size = s
            .and_then(|s| s.size("08K").or(s.sizes.first()))
            .map(|z| z.code.clone())
            .unwrap_or_default();
        let glazing = s
            .and_then(|s| roofwindow::best_glazing_in(s, &size))
            .unwrap_or_default();
        Self {
            series,
            size,
            glazing,
            thermo: false,
            rooflight: true,
            tunnel: false,
        }
    }

    /// The Sun tunnel tool's: the rigid tunnel for profiled roofing,
    /// its 350 mm tube (the size the maker's EPD gives values for).
    pub fn tunnel() -> Self {
        let s = roofwindow::catalogue()
            .iter()
            .find(|s| s.kind == roofwindow::Kind::Tunnel);
        let series = s.map(|s| s.id.clone()).unwrap_or_default();
        let size = s
            .and_then(|s| s.size("0K14").or(s.sizes.first()))
            .map(|z| z.code.clone())
            .unwrap_or_default();
        let glazing = s
            .and_then(|s| roofwindow::best_glazing_in(s, &size))
            .unwrap_or_default();
        Self {
            series,
            size,
            glazing,
            thermo: false,
            rooflight: false,
            tunnel: true,
        }
    }

    fn series(&self) -> Option<&'static Series> {
        roofwindow::series(&self.series)
    }

    /// Its bar's keys' head.
    fn prefix(&self) -> &'static str {
        if self.tunnel {
            "tunnel"
        } else if self.rooflight {
            "rooflight"
        } else {
            "roofwin"
        }
    }

    /// The catalogue's series this tool sets.
    fn catalogue(&self) -> impl Iterator<Item = &'static Series> + '_ {
        roofwindow::catalogue().iter().filter(move |s| {
            if self.tunnel {
                s.kind == roofwindow::Kind::Tunnel
            } else {
                s.kind != roofwindow::Kind::Tunnel && s.kind.on_kerb() == self.rooflight
            }
        })
    }
}

/// Decimal commas in a translated message where the language writes them.
fn commas(s: String) -> String {
    if crate::i18n::lang() == crate::i18n::Lang::En {
        return s;
    }
    commas_in(&s)
}

fn commas_in(s: &str) -> String {
    let b: Vec<char> = s.chars().collect();
    b.iter()
        .enumerate()
        .map(|(i, c)| {
            let digits = i > 0
                && b[i - 1].is_ascii_digit()
                && b.get(i + 1).is_some_and(|n| n.is_ascii_digit());
            if *c == '.' && digits {
                ','
            } else {
                *c
            }
        })
        .collect()
}

fn tr(s: &str) -> String {
    commas(crate::i18n::tr(s))
}

fn capital(s: String) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// A series in words, maker-free: "Kyvné, drevo – biely PU lak,
/// ovládanie hore, 15–90°".
pub fn series_label(s: &Series) -> String {
    let words = s.words();
    let mut t = crate::i18n::tr(words[0]);
    if !s.glass_words.is_empty() {
        t.push_str(&format!(" {}", crate::i18n::tr(&s.glass_words)));
    }
    for w in &words[1..] {
        t.push_str(&format!(", {}", crate::i18n::tr(w)));
    }
    if s.id.contains("thermo") {
        t.push_str(&format!(", {}", crate::i18n::tr("energy-saving")));
    }
    t.push_str(&format!(", {}", s.pitch_range()));
    capital(t)
}

fn size_label(z: &roofwindow::Size) -> String {
    if let Some(d) = z.tube {
        // a sun tunnel by its tube, its frame after it
        return format!(
            "Ø {d:.0} mm ({} {:.0} × {:.0})",
            crate::i18n::tr("frame"),
            z.w,
            z.h
        );
    }
    match z.opening {
        // a rooflight by its building opening, its frame after it
        Some([a, b]) => format!(
            "{a:.0} × {b:.0} mm ({} {:.0} × {:.0})",
            crate::i18n::tr("frame"),
            z.w,
            z.h
        ),
        None => format!("{:.0} × {:.0} mm", z.w, z.h),
    }
}

fn glazing_label(g: &roofwindow::Glazing) -> String {
    let mut t = g.words.clone();
    if let Some(u) = g.uw {
        t.push_str(&format!(", Uw {}", crate::i18n::num(u, 2)));
    }
    if let Some(u) = g.urc {
        // a sun tunnel has no kerb: its U by EN 1873 as the maker writes it
        let sym = if g.uw.is_none() && g.ug.is_none() {
            "U"
        } else {
            "Urc"
        };
        t.push_str(&format!(", {sym} {}", crate::i18n::num(u, 2)));
    }
    if t.is_empty() {
        t = crate::i18n::tr("not given by the maker");
    }
    if g.thermo_only {
        t.push_str(&format!(
            " ({})",
            crate::i18n::tr("with its insulating set")
        ));
    }
    t
}

fn depth_label(d: &roofwindow::Depth) -> String {
    if d.offset.abs() < 1e-6 {
        crate::i18n::tr("standard")
    } else {
        format!(
            "{} {:+.0} mm",
            crate::i18n::tr(if d.offset > 0.0 { "raised" } else { "lowered" }),
            d.offset * 1000.0
        )
    }
}

fn flashing_label(f: &roofwindow::FlashingKind) -> String {
    let mut t = crate::i18n::tr(f.label());
    if let Some(mm) = f.max_profile_mm {
        t.push_str(&format!(" {} {mm:.0} mm", crate::i18n::tr("profile up to")));
    }
    capital(t)
}

/// The roof under `p` with a sloped face there (that on `level` first),
/// or why none takes a window; a rooflight takes a level face too.
fn roof_at(
    model: &Model,
    level: ElementId,
    p: DVec2,
    rooflight: bool,
) -> Result<ElementId, &'static str> {
    let mut flat = false;
    let mut found: Vec<(ElementId, bool)> = vec![];
    for e in model.iter() {
        let ElementKind::Roof(r) = &e.kind else {
            continue;
        };
        let Some(f) = roofwindow::face_at(r, p) else {
            continue;
        };
        if f.g.length() < 1e-3 && !rooflight {
            flat = true;
        } else {
            found.push((e.id, r.level == level));
        }
    }
    found.sort_by_key(|(_, here)| !here);
    found.first().map(|f| f.0).ok_or(if rooflight {
        "Click on a roof: the rooflight is set on it there."
    } else if flat {
        "A roof window goes only into a sloped roof: this face is flat."
    } else {
        "Click on a sloped face of a roof: the roof window is set into it there."
    })
}

/// A click of the Roof window tool: a window of the bar's series and
/// size, its middle where clicked.
pub fn click(
    doc: &mut Document,
    level: ElementId,
    tool: crate::planview::Tool,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), creabim_core::ModelError> {
    let model = doc.model();
    let tunnel = tool == crate::planview::Tool::SunTunnel;
    let rooflight = tool == crate::planview::Tool::Rooflight;
    let roof = match roof_at(model, level, p, rooflight || tunnel) {
        Ok(r) => r,
        Err(why) => {
            state.status = Some(why.into());
            return Ok(());
        }
    };
    let d = if tunnel {
        &state.members.sun_tunnel
    } else if rooflight {
        &state.members.rooflight
    } else {
        &state.members.roof_window
    };
    let Some(mut w) = RoofWindow::new(model, roof, p, &d.series, &d.size) else {
        state.status = Some("Pick the roof window's series and size in the bar.".into());
        return Ok(());
    };
    if d.series()
        .and_then(|s| s.glazing(&d.glazing))
        .is_some_and(|g| g.made_in(&w.size))
    {
        w.glazing = d.glazing.clone();
    }
    w.thermo = d.thermo;
    let c = roofwindow::check(model, &w);
    let s = w.series().expect("a window made of a series");
    if c.pitch < s.pitch[0] - 1e-6 || c.pitch > s.pitch[1] + 1e-6 {
        state.status = Some(format!(
            "Roof pitch {:.1}° is outside the window's range {}: pick another series.",
            c.pitch,
            s.pitch_range()
        ));
        return Ok(());
    }
    let (name, undo) = if tunnel {
        ("Sun tunnel", "Set sun tunnel")
    } else if rooflight {
        ("Rooflight", "Set rooflight")
    } else {
        ("Roof window", "Set roof window")
    };
    let e = Element::new(name, ElementKind::RoofWindow(w));
    let id = e.id;
    doc.commit(creabim_core::Transaction::new(undo).insert(e))?;
    selection.only(id);
    state.status = Some(match c.problems.first() {
        Some(p) => p.clone(),
        None if tunnel => "Sun tunnel set: its Properties show its tube down to the ceiling, the hole there and the extensions it needs.".into(),
        None if rooflight => "Rooflight set: its Properties show the pitch, its kerb and its glazing's values.".into(),
        None => "Roof window set: its Properties show the pitch, the heights above the floor and the rafters either side.".into(),
    });
    Ok(())
}

/// The tool's bar: series, size, glazing, the insulating set.
pub fn tool_options(d: &RoofWindowDraft) -> Vec<serde_json::Value> {
    use serde_json::json;
    let s = d.series();
    let k = d.prefix();
    let mut out = vec![
        if d.tunnel {
            json!({
                "kind": "menu", "key": format!("{k}.series"), "label": "Sun tunnel",
                "value": s.map(series_label).unwrap_or_default(),
                "hint": "For profiled or flat roofing on a sloped roof, or for a flat roof, and the pitches it fits (from the maker's sheets)",
            })
        } else if d.rooflight {
            json!({
                "kind": "menu", "key": format!("{k}.series"), "label": "Rooflight",
                "value": s.map(series_label).unwrap_or_default(),
                "hint": "How it opens, flat glazing or a dome, what it is made of, and the pitches it fits (from the makers' catalogues)",
            })
        } else {
            json!({
                "kind": "menu", "key": format!("{k}.series"), "label": "Roof window",
                "value": s.map(series_label).unwrap_or_default(),
                "hint": "How it opens, what it is made of, where it is worked from, and the pitches it fits (from the makers' catalogues)",
            })
        },
        json!({
            "kind": "menu", "key": format!("{k}.size"), "label": "Size",
            "value": s.and_then(|s| s.size(&d.size)).map(size_label).unwrap_or_default(),
            "hint": if d.tunnel {
                "The tube's diameter and the frame's outside"
            } else if d.rooflight {
                "The building opening it is named by, across × along, and its frame's outside"
            } else {
                "The frame's outside, across the slope × up it"
            },
        }),
        json!({
            "kind": "menu", "key": format!("{k}.glazing"), "label": "Glazing",
            "value": s.and_then(|s| s.glazing(&d.glazing)).map(glazing_label).unwrap_or_default(),
            "hint": "The glazing and the window's Uw by the maker's sheet",
        }),
    ];
    if !d.rooflight && !d.tunnel {
        out.push(json!({
            "kind": "toggle", "id": "member:roofwin.thermo", "label": "Insulating set", "on": d.thermo,
            "icon": "layers",
            "hint": "With the maker's insulating frame and collar round the window: the lower Uw its sheet gives",
        }));
    }
    out.push(json!({"kind": "sep"}));
    out
}

/// The bar's drop-down lists: (action, text, ticked).
pub fn menu_items(d: &RoofWindowDraft, key: &str) -> Option<Vec<(String, String, bool)>> {
    let s = d.series();
    let k = d.prefix();
    let what = key.strip_prefix(k)?.strip_prefix('.')?;
    Some(match what {
        "series" => d
            .catalogue()
            .map(|x| {
                (
                    format!("{k}.series:{}", x.id),
                    series_label(x),
                    x.id == d.series,
                )
            })
            .collect(),
        "size" => s?
            .sizes
            .iter()
            .map(|z| {
                (
                    format!("{k}.size:{}", z.code),
                    size_label(z),
                    z.code == d.size,
                )
            })
            .collect(),
        "glazing" => s?
            .glazings_in(&d.size)
            .map(|g| {
                (
                    format!("{k}.glazing:{}", g.code),
                    glazing_label(g),
                    g.code == d.glazing,
                )
            })
            .collect(),
        _ => return None,
    })
}

/// A pick from the bar's lists; false when it isn't the tool's.
pub fn action(d: &mut RoofWindowDraft, head: &str, arg: &str) -> bool {
    let Some(what) = head
        .strip_prefix(d.prefix())
        .and_then(|h| h.strip_prefix('.'))
    else {
        return false;
    };
    match what {
        "series" => {
            let Some(s) = roofwindow::series(arg) else {
                return true;
            };
            // the nearest size, the same glazing where it has it
            let now = d.series().and_then(|o| o.size(&d.size)).map(|z| (z.w, z.h));
            if let Some(z) = now.and_then(|(w, h)| {
                s.sizes.iter().min_by(|a, b| {
                    let f = |z: &roofwindow::Size| (z.w - w).abs() + (z.h - h).abs();
                    f(a).total_cmp(&f(b))
                })
            }) {
                d.size = z.code.clone();
            } else if s.size(&d.size).is_none() {
                d.size = s.sizes.first().map(|z| z.code.clone()).unwrap_or_default();
            }
            if !s.glazing(&d.glazing).is_some_and(|g| g.made_in(&d.size)) {
                d.glazing = roofwindow::best_glazing_in(s, &d.size).unwrap_or_default();
            }
            d.series = s.id.clone();
        }
        "size" => {
            d.size = arg.to_string();
            if let Some(s) = d.series() {
                if !s.glazing(&d.glazing).is_some_and(|g| g.made_in(&d.size)) {
                    d.glazing = roofwindow::best_glazing_in(s, &d.size).unwrap_or_default();
                }
            }
        }
        "glazing" => d.glazing = arg.to_string(),
        _ => return false,
    }
    true
}

/// A toggle of the bar.
pub fn toggle_option(d: &mut RoofWindowDraft, what: &str) -> bool {
    match what {
        "roofwin.thermo" => d.thermo = !d.thermo,
        _ => return false,
    }
    true
}

/// A roof window's Properties: its series, size, glazing, depth and
/// flashing, its lining, and where it sits, checked. Returns the undo
/// label of what changed, empty when nothing did.
pub fn fields(ui: &mut egui::Ui, model: &Model, w: &mut RoofWindow) -> &'static str {
    let mut label = "";
    let t = crate::i18n::t;
    let Some(s) = w.series() else {
        crate::props::note(ui, t("Unknown roof window series"));
        return label;
    };
    let kerbed = s.kind.on_kerb();
    let tunnel = s.kind == roofwindow::Kind::Tunnel;
    let same =
        |x: &Series| (x.kind == roofwindow::Kind::Tunnel) == tunnel && x.kind.on_kerb() == kerbed;
    crate::props::Combo::new(if tunnel {
        "Sun tunnel"
    } else if kerbed {
        "Rooflight"
    } else {
        "Roof window"
    })
    .selected_text(series_label(s))
    .show_ui(ui, |ui| {
        for x in roofwindow::catalogue().iter().filter(|x| same(x)) {
            if ui.selectable_label(x.id == s.id, series_label(x)).clicked()
                && x.id != s.id
                && w.set_series(&x.id)
            {
                label = "Roof window series";
            }
        }
    });
    let s = w.series().unwrap_or(s);
    crate::props::Combo::new("Size")
        .selected_text(s.size(&w.size).map(size_label).unwrap_or_default())
        .height(320.0)
        .show_ui(ui, |ui| {
            for z in &s.sizes {
                if ui
                    .selectable_label(z.code == w.size, size_label(z))
                    .clicked()
                    && z.code != w.size
                    && w.set_size(&z.code)
                {
                    label = "Roof window size";
                }
            }
        });
    crate::props::Combo::new("Glazing")
        .selected_text(s.glazing(&w.glazing).map(glazing_label).unwrap_or_default())
        .show_ui(ui, |ui| {
            for g in s.glazings_in(&w.size) {
                if ui
                    .selectable_label(g.code == w.glazing, glazing_label(g))
                    .clicked()
                    && g.code != w.glazing
                {
                    w.glazing = g.code.clone();
                    label = "Roof window glazing";
                }
            }
        });
    if s.depths.len() > 1 {
        crate::props::Combo::new("Installation depth")
            .selected_text(s.depth(&w.depth).map(depth_label).unwrap_or_default())
            .show_ui(ui, |ui| {
                for d in &s.depths {
                    if ui
                        .selectable_label(d.code == w.depth, depth_label(d))
                        .clicked()
                        && d.code != w.depth
                    {
                        w.depth = d.code.clone();
                        label = "Roof window depth";
                    }
                }
            });
    }
    if !s.flashings.is_empty() {
        crate::props::Combo::new("Window flashing")
            .selected_text(
                s.flashing(&w.flashing)
                    .map(flashing_label)
                    .unwrap_or_default(),
            )
            .show_ui(ui, |ui| {
                for f in &s.flashings {
                    if ui
                        .selectable_label(f.code == w.flashing, flashing_label(f))
                        .clicked()
                        && f.code != w.flashing
                    {
                        w.flashing = f.code.clone();
                        label = "Roof window flashing";
                    }
                }
            });
    }
    if !kerbed
        && !tunnel
        && crate::props::switch(ui, &mut w.thermo, t("Insulating set"))
            .on_hover_text(t(
                "With the maker's insulating frame and collar round the window: the lower Uw its sheet gives",
            ))
            .changed()
    {
        label = "Roof window insulating set";
    }
    let mut lining = !w.no_lining;
    if !tunnel
        && crate::props::switch(ui, &mut lining, t("Inner lining"))
        .on_hover_text(t(if kerbed {
            "The building opening lined inside (plasterboard), plumb all round up into the kerb"
        } else {
            "The lining round it inside (plasterboard): the lower one plumb, the upper one level, as the makers' installation sheets show"
        }))
        .changed()
    {
        w.no_lining = !lining;
        label = "Roof window lining";
    }
    // where it sits, checked
    let c = roofwindow::check(model, w);
    // a rooflight on a level roof turns in plan
    if (kerbed || tunnel) && c.pitch.abs() < 1e-6 && roofwindow::place(model, w).is_some() {
        let mut deg = w.angle.to_degrees();
        if crate::props::row(ui, "Rotation", |ui| {
            crate::props::fill(
                ui,
                egui::DragValue::new(&mut deg)
                    .range(-360.0..=360.0)
                    .speed(1.0)
                    .max_decimals(1)
                    .suffix("°"),
            )
            .on_hover_text(t("Which way its length runs in plan, on a level roof"))
            .changed()
        }) {
            w.angle = deg.to_radians();
            label = "Rooflight rotation";
        }
    }
    if let Some(b) = c.bottom {
        let mut h = b;
        if crate::props::row(ui, "Bottom edge above the floor", |ui| {
            crate::props::fill(
                ui,
                egui::DragValue::new(&mut h)
                    .range(-5.0..=20.0)
                    .speed(0.01)
                    .max_decimals(3)
                    .suffix(" m"),
            )
            .on_hover_text(t(
                "Typed or dragged, the window slides up or down its slope to it",
            ))
            .changed()
        }) && (h - b).abs() > 1e-6
            && roofwindow::set_bottom(model, w, h)
        {
            label = "Roof window height";
        }
    }
    let p = w.performance();
    let mut lines = vec![format!(
        "{}: {}° ({} {})",
        t("Roof pitch"),
        crate::i18n::num(c.pitch, 1),
        t(if tunnel {
            "the sun tunnel fits"
        } else {
            "the window fits"
        }),
        s.pitch_range()
    )];
    if let Some(b) = c.top {
        lines.push(format!(
            "{}: {} m",
            t("Top edge above the floor"),
            crate::i18n::num(b, 2)
        ));
    }
    let top = match s.top {
        [Some(a), Some(z)] => format!("{}–{} m", crate::i18n::num(a, 2), crate::i18n::num(z, 2)),
        [Some(a), None] => format!("≥ {} m", crate::i18n::num(a, 2)),
        _ => String::new(),
    };
    if let Some(range) = s.bottom {
        lines.push(format!(
            "{}: {}–{} m, {}: {}",
            t("The maker sets the bottom edge"),
            crate::i18n::num(range[0], 2),
            crate::i18n::num(range[1], 2),
            t("the top edge"),
            top
        ));
    }
    if kerbed {
        // its frame's outside and its kerb, from the maker's sections
        lines.push(format!(
            "{}: {:.0} × {:.0} mm",
            t("Frame outside"),
            w.width * 1000.0,
            w.length * 1000.0
        ));
        if let (Some(k), Some(p)) = (s.kerb, roofwindow::place(model, w)) {
            let mut l = format!("{}: {:.0} mm", t("Kerb height"), k * 1000.0);
            if let Some((a, b)) = p.wedge {
                l.push_str(&format!(
                    ", {} {:.0}–{:.0} mm",
                    t("wedge adapter"),
                    a * 1000.0,
                    b * 1000.0
                ));
            }
            let total = p.kerb + p.wedge.map_or(0.0, |(a, b)| a.max(b)) + p.body;
            l.push_str(&format!(
                ", {} {:.0} mm",
                t("top above the roof"),
                total * 1000.0
            ));
            lines.push(l);
        }
    }
    if tunnel {
        // its frame, its tube down to the ceiling and the hole there
        lines.push(format!(
            "{}: {:.0} × {:.0} mm",
            t("Frame outside"),
            w.width * 1000.0,
            w.length * 1000.0
        ));
        if let Some(tb) = roofwindow::tube(model, w) {
            let mut l = format!("{}: Ø {:.0} mm", t("Light tube"), tb.d * 1000.0);
            if let Some(len) = tb.length() {
                l.push_str(&format!(
                    ", {} {} m",
                    t("length about"),
                    crate::i18n::num(len, 2)
                ));
            }
            lines.push(l);
            if tb.end.is_some() {
                lines.push(format!(
                    "{}: Ø {:.0} mm",
                    t("Hole in the ceiling"),
                    tb.hole * 1000.0
                ));
            }
        }
        if let Some([a, b]) = s.reach {
            lines.push(format!(
                "{}: {}–{} m",
                t("The basic set reaches from the ceiling to the battens"),
                crate::i18n::num(a, 2),
                crate::i18n::num(b, 2)
            ));
        }
    }
    if let Some(a) = w.glazed_area().filter(|_| !tunnel) {
        lines.push(format!(
            "{}: {} m²",
            t("Effective glazing area"),
            crate::i18n::num(a, 2)
        ));
    }
    if let Some(u) = p.uw {
        lines.push(format!("Uw: {} W/(m²K)", crate::i18n::num(u, 2)));
    }
    if let Some(u) = w.glazing().and_then(|g| g.urc).filter(|_| tunnel) {
        lines.push(format!(
            "U: {} W/(m²K) ({})",
            crate::i18n::num(u, 2),
            t("the maker's, EN 1873")
        ));
    } else if let Some(u) = w.glazing().and_then(|g| g.urc) {
        lines.push(format!(
            "Urc: {} W/(m²K) ({})",
            crate::i18n::num(u, 2),
            t("with its kerb, EN 1873")
        ));
    }
    if let Some(gap) = c
        .rafters
        .gap
        .filter(|_| !kerbed && s.rafter_gap != [0.0, 0.0])
    {
        lines.push(format!(
            "{}: {} m ({} {}–{} m)",
            t("Clear gap between the rafters"),
            crate::i18n::num(gap, 3),
            t("needs"),
            crate::i18n::num(w.width + s.rafter_gap[0], 3),
            crate::i18n::num(w.width + s.rafter_gap[1], 3),
        ));
    }
    for l in lines {
        crate::props::note(ui, l);
    }
    for m in &c.problems {
        ui.colored_label(ui.visuals().warn_fg_color, format!("⚠ {}", tr(m)));
    }
    for m in &c.notes {
        crate::props::note(ui, tr(m));
    }
    // what the window list says of it in words
    ui.separator();
    ui.label(egui::RichText::new(t("In the window list")).strong());
    let mut texts = w.texts.clone().unwrap_or_default();
    let mut changed = false;
    for (text, v, hint) in [
        ("Execution", &mut texts.execution, "How it is made: profiles, system, leaves. Left empty, the list writes what the model tells."),
        ("Finish", &mut texts.finish, "Its surface: colour, texture. Left empty, the list writes its material."),
        ("Note", &mut texts.note, "Glazing, fittings, anything else. Left empty, the list writes its glazing and flashing."),
    ] {
        changed |= crate::props::row(ui, text, |ui| {
            ui.add(
                egui::TextEdit::multiline(v)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            )
            .on_hover_text(t(hint))
            .changed()
        });
    }
    if changed {
        w.texts = (!texts.is_empty()).then_some(texts);
        label = "Joinery list texts";
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_series_meets_the_uw_requirement() {
        let d = RoofWindowDraft::default();
        let s = d.series().expect("a series");
        assert!(s.size(&d.size).is_some());
        let g = s.glazing(&d.glazing).expect("a glazing");
        assert!(g.uw.unwrap() <= 0.6);
    }

    #[test]
    fn a_series_pick_keeps_the_size_nearest() {
        let mut d = RoofWindowDraft::default();
        let other = roofwindow::catalogue()
            .iter()
            .find(|s| s.id != d.series && s.id.ends_with("-a"))
            .unwrap();
        assert!(action(&mut d, "roofwin.series", &other.id));
        let z = other.size(&d.size).expect("a size of the new series");
        assert!((z.w - 780.0).abs() < 5.0 && (z.h - 1178.0).abs() < 5.0);
        assert!(other.glazing(&d.glazing).is_some());
    }

    #[test]
    fn the_rooflight_tool_lists_only_rooflights_and_glazings_made_in_its_size() {
        let mut d = RoofWindowDraft::rooflight();
        assert!(d.series().unwrap().kind.on_kerb());
        let series = menu_items(&d, "rooflight.series").unwrap();
        assert!(!series.is_empty());
        assert!(series
            .iter()
            .all(|(a, _, _)| roofwindow::series(a.split(':').nth(1).unwrap())
                .unwrap()
                .kind
                .on_kerb()));
        // the roof window tool's keys are not its
        assert!(menu_items(&d, "roofwin.series").is_none());
        assert!(!action(&mut d, "roofwin.size", "31K"));
        // 90 × 60 is made with the triple glazing only
        assert!(action(&mut d, "rooflight.series", "flat-electric-b"));
        assert!(action(&mut d, "rooflight.glazing", "DU8"));
        assert!(action(&mut d, "rooflight.size", "31K"));
        assert_eq!(d.glazing, "DU6");
        let g = menu_items(&d, "rooflight.glazing").unwrap();
        assert_eq!(g.len(), 1);
        // the bar has no insulating set
        assert!(tool_options(&d)
            .iter()
            .all(|v| v["id"] != "member:roofwin.thermo"));
    }

    #[test]
    fn the_sun_tunnel_tool_lists_only_sun_tunnels() {
        let mut d = RoofWindowDraft::tunnel();
        assert_eq!(d.series().unwrap().kind, roofwindow::Kind::Tunnel);
        let series = menu_items(&d, "tunnel.series").unwrap();
        assert_eq!(series.len(), 3);
        // the other tools' lists hold none
        assert!(
            menu_items(&RoofWindowDraft::rooflight(), "rooflight.series")
                .unwrap()
                .iter()
                .all(|(a, _, _)| !a.contains("tunnel"))
        );
        assert!(menu_items(&RoofWindowDraft::default(), "roofwin.series")
            .unwrap()
            .iter()
            .all(|(a, _, _)| !a.contains("tunnel")));
        // the flat roof's takes its one size
        assert!(action(&mut d, "tunnel.series", "tunnel-flat-v"));
        assert_eq!(d.size, "0K14");
        let sizes = menu_items(&d, "tunnel.size").unwrap();
        assert!(sizes[0].1.starts_with("Ø 350 mm"));
    }

    #[test]
    fn commas_only_between_digits() {
        assert_eq!(commas_in("Uw 0.58. Ok 1.2"), "Uw 0,58. Ok 1,2");
    }
}
