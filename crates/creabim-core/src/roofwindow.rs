//! Roof windows (strešné okná), as the makers' catalogues and data sheets
//! give them (George 2026-12-16): set only into a sloped roof, its
//! build-up cut round the frame the way the makers' installation sheets
//! show (the lower lining plumb, the upper one level), with the makers'
//! sizes, ways of opening, materials, glazing and installation heights.
//!
//! The catalogue (`data/roof-windows.json`) keeps each maker's series
//! for its data only: what is written out (lists, take-off, data
//! standard, IFC) is the generic kind by opening and material, as the
//! project prescribes it (George 2026-12-16 "stačí typ podľa materiálu,
//! všeobecne").

use crate::{ElementId, ElementKind, Model};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// How a roof window opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Opening {
    /// Kyvné: the sash turns on an axis across its middle.
    #[default]
    Pivot,
    /// Výklopno-kyvné: hung at the top, and turning for cleaning.
    TopHungPivot,
    /// Neotváravý: a rooflight that does not open.
    Fixed,
    /// Opened by hand with a rod hooked onto it.
    Rod,
    /// Opened by an electric motor.
    Electric,
}

impl Opening {
    pub fn label(self) -> &'static str {
        match self {
            Opening::Pivot => "Centre-pivot",
            Opening::TopHungPivot => "Top-hung and pivot",
            Opening::Fixed => "Non-opening",
            Opening::Rod => "Opened by a rod",
            Opening::Electric => "Electrically opened",
        }
    }
}

/// What its frame and sash are made of and how they are finished.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Finish {
    /// Pine, clear lacquer.
    #[default]
    WoodClear,
    /// Pine, white acrylic lacquer.
    WoodWhite,
    /// Pine, white polyurethane lacquer (for humid rooms).
    WoodPu,
    /// White PVC profiles clad with aluminium.
    Pvc,
    /// A black polyurethane frame with its flashing in one (a sun
    /// tunnel's, the maker's EPD).
    Pur,
    /// Not given by the maker.
    Unstated,
}

impl Finish {
    pub fn label(self) -> &'static str {
        match self {
            Finish::WoodClear => "timber, clear lacquer",
            Finish::WoodWhite => "timber, white lacquer",
            Finish::WoodPu => "timber, white polyurethane lacquer",
            Finish::Pvc => "plastic (PVC), white",
            Finish::Pur => "black polyurethane frame with integrated flashing",
            Finish::Unstated => "",
        }
    }

    pub fn is_timber(self) -> bool {
        matches!(self, Finish::WoodClear | Finish::WoodWhite | Finish::WoodPu)
    }
}

/// Where the window is worked from: its handle or control bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Control {
    #[default]
    Top,
    Bottom,
    /// A rooflight: worked as it opens (rod, motor) or not at all.
    None,
}

impl Control {
    pub fn label(self) -> &'static str {
        match self {
            Control::Top => "control bar at the top",
            Control::Bottom => "handle at the bottom",
            Control::None => "",
        }
    }
}

/// What kind of roof light a series is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// A roof window, in the plane of a sloped roof.
    #[default]
    Pitched,
    /// A rooflight with flat glazing on a kerb, for flat and low
    /// roofs (strešný svetlík).
    Flat,
    /// A rooflight with a dome on a kerb.
    Dome,
    /// A sun tunnel (svetlovod): a frame with its glass module on the
    /// roof, a rigid tube down to the ceiling under it and a diffuser in
    /// the ceiling (George 2026-12-17 "pozri na stránkach velux").
    Tunnel,
}

impl Kind {
    /// A rooflight on a kerb, not a roof window in the roof's plane.
    pub fn on_kerb(self) -> bool {
        matches!(self, Kind::Flat | Kind::Dome)
    }

    /// It rests on the roof's top (a rooflight, a sun tunnel), so it
    /// takes a level face too; a roof window lies in the roof's plane.
    pub fn on_top(self) -> bool {
        self != Kind::Pitched
    }
}

/// A catalogue size: the frame's outside, mm (`h` up the slope).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Size {
    pub code: String,
    pub w: f64,
    pub h: f64,
    /// The glazing's effective daylight area, m².
    #[serde(default)]
    pub area: Option<f64>,
    /// A rooflight's building opening (rozmer stavebného otvoru, the
    /// size it is named by), mm: across, up.
    #[serde(default)]
    pub opening: Option<[f64; 2]>,
    /// Its glazing's size, mm.
    #[serde(default)]
    pub glass: Option<[f64; 2]>,
    /// The frame's height (flat glazing) or the whole window's (dome),
    /// mm, from the kerb's top.
    #[serde(default)]
    pub height: Option<f64>,
    /// The wedge adapter's low and high ends, mm.
    #[serde(default)]
    pub wedge: Option<[f64; 2]>,
    /// The kerb's inside, and its outside with its flange, mm.
    #[serde(default)]
    pub kerb_in: Option<[f64; 2]>,
    #[serde(default)]
    pub flange: Option<[f64; 2]>,
    /// A sun tunnel's tube, its diameter, mm.
    #[serde(default)]
    pub tube: Option<f64>,
    /// A sun tunnel's hole in the ceiling for its ring, its diameter, mm.
    #[serde(default)]
    pub ceiling_hole: Option<f64>,
}

/// A glazing unit the series is made with, and the window's values with
/// it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Glazing {
    pub code: String,
    /// Its panes and cavities, as the maker writes them.
    #[serde(default)]
    pub build: String,
    /// In words: "trojsklo, argón".
    #[serde(default)]
    pub words: String,
    #[serde(default)]
    pub ug: Option<f64>,
    #[serde(default)]
    pub uw: Option<f64>,
    /// Uw with the maker's insulating flashing (thermo) set.
    #[serde(default)]
    pub uw_thermo: Option<f64>,
    #[serde(default)]
    pub g: Option<f64>,
    #[serde(default)]
    pub tv: Option<f64>,
    #[serde(default)]
    pub rw: Option<f64>,
    /// Sold only with the insulating flashing set.
    #[serde(default)]
    pub thermo_only: bool,
    /// A rooflight's U with its kerb (EN 1873, Urc).
    #[serde(default)]
    pub urc: Option<f64>,
    /// The sizes it is made in; none: every size of the series.
    #[serde(default)]
    pub sizes: Vec<String>,
}

impl Glazing {
    /// Whether it is made in size `code`.
    pub fn made_in(&self, code: &str) -> bool {
        self.sizes.is_empty() || self.sizes.iter().any(|c| c == code)
    }
}

/// How deep the frame sits in the roofing: its rise over the standard.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Depth {
    pub code: String,
    /// m, up from the standard position.
    pub offset: f64,
}

/// A flashing for a kind of roofing.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FlashingKind {
    pub code: String,
    /// "profiled", "high-profiled" or "flat".
    pub roofing: String,
    #[serde(default)]
    pub max_profile_mm: Option<f64>,
}

impl FlashingKind {
    pub fn label(&self) -> &'static str {
        match self.roofing.as_str() {
            "flat" => "flashing for flat roofing",
            "high-profiled" => "flashing for high-profiled roofing",
            _ => "flashing for profiled roofing",
        }
    }
}

/// One maker's series of roof windows: what the catalogue gives.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Series {
    pub id: String,
    /// A roof window or a rooflight on a kerb.
    #[serde(default)]
    pub kind: Kind,
    pub opening: Opening,
    pub finish: Finish,
    pub control: Control,
    /// The pitches it may be set in, degrees.
    pub pitch: [f64; 2],
    /// The clear gap between rafters it takes, beyond its width, m.
    #[serde(default)]
    pub rafter_gap: [f64; 2],
    #[serde(default)]
    pub rafter_source: String,
    #[serde(default)]
    pub depths: Vec<Depth>,
    #[serde(default)]
    pub depth_source: String,
    #[serde(default)]
    pub flashings: Vec<FlashingKind>,
    #[serde(default)]
    pub flashing_source: String,
    /// The cladding's colour.
    #[serde(default)]
    pub cladding: String,
    pub sizes: Vec<Size>,
    pub glazings: Vec<Glazing>,
    /// Its bottom edge above the floor, m: from, to (none: a rooflight,
    /// no installation height).
    #[serde(default)]
    pub bottom: Option<[f64; 2]>,
    /// Its top edge above the floor, m: from, to (none: no limit).
    #[serde(default)]
    pub top: [Option<f64>; 2],
    /// A rooflight's kerb, its height, m.
    #[serde(default)]
    pub kerb: Option<f64>,
    /// A flat-glazed rooflight on a roof flatter than this (degrees)
    /// sits on the maker's wedge adapter, so its glazing falls.
    #[serde(default)]
    pub wedge_below: Option<f64>,
    /// What its glass or dome is, in words.
    #[serde(default)]
    pub glass_words: String,
    #[serde(default)]
    pub heights_source: String,
    /// A sun tunnel: how far its basic set reaches from the ceiling's
    /// face to the top of the battens (measured in the tunnel's middle),
    /// m: from, to.
    #[serde(default)]
    pub reach: Option<[f64; 2]>,
    /// A sun tunnel's basic tube, its length, m: from, to; the longest
    /// with extensions; the extensions' lengths, m.
    #[serde(default)]
    pub tube_length: Option<[f64; 2]>,
    #[serde(default)]
    pub tube_max: Option<f64>,
    #[serde(default)]
    pub extensions: Vec<f64>,
    #[serde(default)]
    pub tube_source: String,
    /// The catalogue and data sheets: for the program only, never
    /// written out.
    pub source: String,
}

impl Series {
    pub fn size(&self, code: &str) -> Option<&Size> {
        self.sizes.iter().find(|s| s.code == code)
    }

    pub fn glazing(&self, code: &str) -> Option<&Glazing> {
        self.glazings.iter().find(|g| g.code == code)
    }

    pub fn depth(&self, code: &str) -> Option<&Depth> {
        self.depths.iter().find(|d| d.code == code)
    }

    pub fn flashing(&self, code: &str) -> Option<&FlashingKind> {
        self.flashings.iter().find(|d| d.code == code)
    }

    /// The generic kind, as the lists write it: "Kyvné strešné okno,
    /// drevené, biely polyuretánový lak, ovládanie hore" (English keys,
    /// each translated).
    pub fn words(&self) -> Vec<&'static str> {
        [
            self.opening.label(),
            self.finish.label(),
            self.control.label(),
        ]
        .into_iter()
        .filter(|w| !w.is_empty())
        .collect()
    }

    /// The glazings made in size `code`.
    pub fn glazings_in<'a>(&'a self, code: &'a str) -> impl Iterator<Item = &'a Glazing> {
        self.glazings.iter().filter(move |g| g.made_in(code))
    }

    /// The pitches it fits, degrees, in words: "15–90°".
    pub fn pitch_range(&self) -> String {
        format!("{}–{}°", self.pitch[0], self.pitch[1])
    }
}

#[derive(Deserialize)]
struct File {
    series: Vec<Series>,
}

/// Every series the catalogue knows.
pub fn catalogue() -> &'static [Series] {
    static C: std::sync::OnceLock<Vec<Series>> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        serde_json::from_str::<File>(include_str!("../data/roof-windows.json"))
            .expect("roof-windows.json")
            .series
    })
}

pub fn series(id: &str) -> Option<&'static Series> {
    catalogue().iter().find(|s| s.id == id)
}

/// A roof window set into a sloped roof: the middle of its frame in
/// plan, its catalogue series, size and glazing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoofWindow {
    /// The roof it is set in.
    pub roof: ElementId,
    /// The roof's level, kept with it.
    pub level: ElementId,
    /// The middle of its frame, in plan.
    pub at: DVec2,
    /// A rooflight on a level roof: which way its length runs in plan,
    /// radians (on a slope it runs up the slope).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle: f64,
    /// Its series in the catalogue.
    pub series: String,
    /// Its size code in the series.
    pub size: String,
    /// The frame's outside across the slope and up it, m: the size's,
    /// kept should the catalogue change.
    pub width: f64,
    pub length: f64,
    /// Its glazing code in the series.
    pub glazing: String,
    /// Its installation depth's code in the series.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub depth: String,
    /// Its flashing's code in the series.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub flashing: String,
    /// With the maker's insulating frame and flashing (thermo / Energy).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub thermo: bool,
    /// No inner lining (ostenie) round it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_lining: bool,
    /// Its material for the drawings and lists; none: by its finish.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<ElementId>,
    /// The list's texts typed over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texts: Option<crate::joinery::JoineryTexts>,
}

impl RoofWindow {
    /// A window of `series`' size `size` in `roof` at `at`, its first
    /// glazing, depth and flashing.
    pub fn new(
        model: &Model,
        roof: ElementId,
        at: DVec2,
        series: &str,
        size: &str,
    ) -> Option<Self> {
        let s = self::series(series)?;
        let z = s.size(size)?;
        let level = match &model.get(roof)?.kind {
            ElementKind::Roof(r) => r.level,
            _ => return None,
        };
        // the best glazing that needs no insulating set of its own
        let glazing = best_glazing_in(s, size)?;
        Some(Self {
            roof,
            level,
            at,
            angle: 0.0,
            series: series.into(),
            size: size.into(),
            width: z.w / 1000.0,
            length: z.h / 1000.0,
            glazing,
            depth: s.depths.first().map(|d| d.code.clone()).unwrap_or_default(),
            flashing: s
                .flashings
                .first()
                .map(|d| d.code.clone())
                .unwrap_or_default(),
            thermo: false,
            no_lining: false,
            material: None,
            texts: None,
        })
    }

    pub fn series(&self) -> Option<&'static Series> {
        series(&self.series)
    }

    /// A rooflight on a kerb (flat glazing or a dome).
    pub fn on_kerb(&self) -> bool {
        self.series().is_some_and(|s| s.kind.on_kerb())
    }

    /// A sun tunnel (svetlovod).
    pub fn is_tunnel(&self) -> bool {
        self.series().is_some_and(|s| s.kind == Kind::Tunnel)
    }

    /// Resting on the roof's top: a rooflight or a sun tunnel.
    pub fn on_top(&self) -> bool {
        self.series().is_some_and(|s| s.kind.on_top())
    }

    pub fn size(&self) -> Option<&'static Size> {
        self.series()?.size(&self.size)
    }

    /// The size it is named and listed by, m: a rooflight's building
    /// opening (the maker's "rozmer okna"), a roof window's frame.
    pub fn nominal(&self) -> (f64, f64) {
        match self.size().and_then(|z| z.opening) {
            Some([a, b]) if self.on_kerb() => (a / 1000.0, b / 1000.0),
            _ => (self.width, self.length),
        }
    }

    pub fn glazing(&self) -> Option<&'static Glazing> {
        self.series()?.glazing(&self.glazing)
    }

    /// Its thermal and optical values: the glazing's, with the
    /// insulating set's Uw where it has one.
    pub fn performance(&self) -> crate::joinery::Performance {
        let Some(g) = self.glazing() else {
            return Default::default();
        };
        let thermo = self.thermo || g.thermo_only;
        crate::joinery::Performance {
            product: String::new(),
            uw: if thermo { g.uw_thermo.or(g.uw) } else { g.uw },
            g: g.g,
            tv: g.tv,
            rw: g.rw,
        }
    }

    /// The size the frame's daylight comes through: the effective
    /// glazing area, m².
    pub fn glazed_area(&self) -> Option<f64> {
        let s = self.series().filter(|s| s.kind != Kind::Tunnel)?;
        s.size(&self.size).and_then(|z| z.area).or_else(|| {
            // a series that gives none: a pivot window of its maker's of
            // the same size (the code's symbol in brackets)
            catalogue()
                .iter()
                .filter(|o| o.id.ends_with(&s.id[s.id.len().saturating_sub(2)..]))
                .find_map(|o| o.size(&self.size).and_then(|z| z.area))
        })
    }

    /// How wide the frame and sash show round the glass, m: one band all
    /// round that leaves the effective glazing area, as the maker's
    /// sections give it (VELUX GGL: (Ew − Sw) / 2 = 89,5 mm, its CK02
    /// area 0,22 m² → 90 mm).
    pub fn band(&self) -> f64 {
        let (w, h) = (self.width, self.length);
        let Some(a) = self.glazed_area().filter(|a| *a > 0.0 && *a < w * h) else {
            return 0.09_f64.min(w.min(h) / 4.0);
        };
        // (w − 2b)(h − 2b) = a
        let p = w + h;
        let disc = p * p - 4.0 * (w * h - a);
        ((p - disc.max(0.0).sqrt()) / 4.0).clamp(0.0, w.min(h) / 3.0)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(self.width > 0.1 && self.length > 0.1 && self.width < 5.0 && self.length < 5.0) {
            return Err("a roof window's size is out of range".into());
        }
        if !self.at.is_finite() {
            return Err("a roof window needs a place".into());
        }
        Ok(())
    }
}

impl RoofWindow {
    /// Take size `code` of its series: its frame's outside with it.
    pub fn set_size(&mut self, code: &str) -> bool {
        let Some(z) = self.series().and_then(|s| s.size(code)) else {
            return false;
        };
        self.size = z.code.clone();
        self.width = z.w / 1000.0;
        self.length = z.h / 1000.0;
        // a glazing not made in this size: the best that is
        let s = self.series().expect("series");
        if !s
            .glazing(&self.glazing)
            .is_some_and(|g| g.made_in(&self.size))
        {
            if let Some(g) = best_glazing_in(s, &self.size) {
                self.glazing = g;
            }
        }
        true
    }

    /// Take series `id`: the size nearest its present one, the same
    /// glazing, depth and flashing where the series has them, else its
    /// best glazing and its first depth and flashing.
    pub fn set_series(&mut self, id: &str) -> bool {
        let Some(s) = self::series(id) else {
            return false;
        };
        let (w, h) = (self.width * 1000.0, self.length * 1000.0);
        let Some(z) = s.sizes.iter().min_by(|a, b| {
            let d = |z: &Size| (z.w - w).abs() + (z.h - h).abs();
            d(a).total_cmp(&d(b))
        }) else {
            return false;
        };
        self.series = s.id.clone();
        self.set_size(&z.code.clone());
        if !s
            .glazing(&self.glazing)
            .is_some_and(|g| g.made_in(&self.size))
        {
            self.glazing = best_glazing_in(s, &self.size).unwrap_or_default();
        }
        if s.depth(&self.depth).is_none() {
            self.depth = s.depths.first().map(|d| d.code.clone()).unwrap_or_default();
        }
        if s.flashing(&self.flashing).is_none() {
            self.flashing = s
                .flashings
                .first()
                .map(|d| d.code.clone())
                .unwrap_or_default();
        }
        true
    }
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// A series' best glazing that needs no insulating set of its own.
pub fn best_glazing(s: &Series) -> Option<String> {
    s.glazings
        .iter()
        .filter(|g| !g.thermo_only && g.uw.is_some())
        .min_by(|a, b| a.uw.unwrap_or(9.0).total_cmp(&b.uw.unwrap_or(9.0)))
        .or(s.glazings.first())
        .map(|g| g.code.clone())
}

/// The best glazing of a series made in size `code` (none made in it:
/// the series' best).
pub fn best_glazing_in(s: &Series, code: &str) -> Option<String> {
    s.glazings_in(code)
        .filter(|g| !g.thermo_only && g.uw.is_some())
        .min_by(|a, b| a.uw.unwrap_or(9.0).total_cmp(&b.uw.unwrap_or(9.0)))
        .or_else(|| s.glazings_in(code).next())
        .or(s.glazings.first())
        .map(|g| g.code.clone())
}

/// Its grips, on the frame's top: the middle (moves it on its face; no
/// direction), the bottom and top edges' middles and the two sides'
/// middles (each slides along the direction given, the frame taking the
/// series' size nearest, the opposite edge staying).
pub fn grips(model: &Model, w: &RoofWindow) -> Vec<(DVec3, Option<DVec2>)> {
    let Some(p) = place(model, w) else {
        return vec![(w.at.extend(0.0), None)];
    };
    let t = w.width / 2.0;
    let at = |s: f64, a: f64| {
        let q = p.point(s, a);
        q.extend(p.frame_top(q))
    };
    vec![
        (at(0.0, 0.0), None),
        (at(p.s0, 0.0), Some(p.up)),
        (at(p.s1, 0.0), Some(p.up)),
        (at(0.0, -t), Some(p.across)),
        (at(0.0, t), Some(p.across)),
    ]
}

/// Slide it up or down its slope so its frame's bottom edge stands `h`
/// above the floor under it (the makers' installation height); false
/// where it has no slope or floor.
pub fn set_bottom(model: &Model, w: &mut RoofWindow, h: f64) -> bool {
    let (Some(p), Some(now)) = (place(model, w), check(model, w).bottom) else {
        return false;
    };
    if p.grad < 1e-6 || w.on_top() {
        return false;
    }
    w.at += p.up * ((h - now) / p.grad);
    true
}

/// Grip `i` dragged to `now` (plan): see [`grips`].
pub fn drag(model: &Model, w: &mut RoofWindow, i: usize, now: DVec2) -> Result<(), String> {
    if i == 0 {
        w.at = now;
        return Ok(());
    }
    let p = place(model, w).ok_or("the roof window is off its roof's slope")?;
    let s = w.series().ok_or("unknown roof window series")?;
    let cos = 1.0 / (1.0 + p.grad * p.grad).sqrt();
    let (w0, h0) = (w.width * 1000.0, w.length * 1000.0);
    let rel = now - p.at;
    let (z, shift) = match i {
        1 | 2 => {
            // the edge dragged up or down the slope, the other staying
            let fixed = if i == 1 { p.s1 } else { p.s0 };
            let to = rel.dot(p.up);
            let want = (fixed - to).abs() / cos * 1000.0;
            let z = s
                .sizes
                .iter()
                .filter(|z| (z.w - w0).abs() < 3.0)
                .min_by(|a, b| (a.h - want).abs().total_cmp(&(b.h - want).abs()))
                .ok_or("no other length of this width in the series")?;
            let half = z.h / 2000.0 * cos;
            let mid = if i == 1 { fixed - half } else { fixed + half };
            (z, p.up * mid)
        }
        3 | 4 => {
            let half = w.width / 2.0;
            let fixed = if i == 3 { half } else { -half };
            let to = rel.dot(p.across);
            let want = (fixed - to).abs() * 1000.0;
            let z = s
                .sizes
                .iter()
                .filter(|z| (z.h - h0).abs() < 3.0)
                .min_by(|a, b| (a.w - want).abs().total_cmp(&(b.w - want).abs()))
                .ok_or("no other width of this length in the series")?;
            let half = z.w / 2000.0;
            let mid = if i == 3 { fixed - half } else { fixed + half };
            (z, p.across * mid)
        }
        _ => return Err("no such handle".into()),
    };
    let code = z.code.clone();
    w.set_size(&code);
    w.at = p.at + shift;
    Ok(())
}

/// What makes two roof windows alike (one kind in the window list, one
/// mark): all but where they are and which roof they are in.
pub fn kind_key(w: &RoofWindow) -> String {
    let mut plain = w.clone();
    plain.roof = ElementId::NIL;
    plain.level = ElementId::NIL;
    plain.at = DVec2::ZERO;
    plain.angle = 0.0;
    format!("roof {plain:?}")
}

/// Where a roof window lies: the face of its roof, the slope's frame and
/// the heights it is set at.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// Up the slope in plan, and across it (to the left looking up).
    pub up: DVec2,
    pub across: DVec2,
    /// The slope, rise over run.
    pub grad: f64,
    /// The slope, degrees.
    pub pitch: f64,
    /// The frame's bottom and top edges along `up` from its middle, plan.
    pub s0: f64,
    pub s1: f64,
    /// Heights at a point in plan: the roof's top, its underside, and
    /// the window's plane (the frame's underside, on the top of the
    /// rafters' layer), absolute.
    top_c: f64,
    under_c: f64,
    plane_c: f64,
    /// The frame's top above the roof's top, upright.
    pub rise: f64,
    pub at: DVec2,
    /// A rooflight: its kerb's height, square to the roof, m (0: a roof
    /// window).
    pub kerb: f64,
    /// A rooflight on the maker's wedge adapter: the adapter's height
    /// at the low and the high end, m.
    pub wedge: Option<(f64, f64)>,
    /// A rooflight's frame (flat glazing) or whole height (dome) over
    /// its kerb and wedge, m.
    pub body: f64,
}

impl Place {
    fn along(&self, p: DVec2) -> f64 {
        (p - self.at).dot(self.up)
    }

    /// The roof's top at `p`.
    pub fn top(&self, p: DVec2) -> f64 {
        self.top_c + self.grad * self.along(p)
    }

    /// The roof's underside at `p`.
    pub fn under(&self, p: DVec2) -> f64 {
        self.under_c + self.grad * self.along(p)
    }

    /// The window's plane at `p`: its frame's underside.
    pub fn plane(&self, p: DVec2) -> f64 {
        self.plane_c + self.grad * self.along(p)
    }

    /// The frame's top at `p`.
    pub fn frame_top(&self, p: DVec2) -> f64 {
        self.top(p) + self.rise
    }

    /// A point `s` up the slope (plan) and `t` across from the middle.
    pub fn point(&self, s: f64, t: f64) -> DVec2 {
        self.at + self.up * s + self.across * t
    }

    /// The point `s` up and `t` across on the window's plane, raised by
    /// `lift` square to it.
    pub fn on_plane(&self, s: f64, t: f64, lift: f64) -> DVec3 {
        let p = self.point(s, t);
        let n = self.normal();
        p.extend(self.plane(p)) + n * lift
    }

    /// The slope's normal, out of the roof.
    pub fn normal(&self) -> DVec3 {
        (-self.up * self.grad).extend(1.0).normalize()
    }

    /// Up the slope as a 3D direction along the roof.
    pub fn slope_dir(&self) -> DVec3 {
        self.up.extend(self.grad).normalize()
    }
}

/// The face of `roof` under `p` (plan), with the slope it climbs: none
/// where `p` is off the roof.
pub fn face_at(roof: &crate::Roof, p: DVec2) -> Option<crate::members::RoofFace> {
    roof.faces()
        .into_iter()
        .find(|f| crate::polygon::contains(&f.outline, p))
}

/// How far below the roof's top (square to the slope) its rafters' layer
/// begins: the layers above it (roofing, laths, counter-laths, membrane)
/// together. None in the build-up: the whole roof.
fn above_structure(model: &Model, roof: &crate::Element, r: &crate::Roof) -> f64 {
    let Some((_, a)) = crate::assembly::assembly_of(model, roof) else {
        return r.thickness;
    };
    let mut d = 0.0;
    for l in &a.layers {
        if matches!(
            l.function,
            crate::LayerFunction::Structure | crate::LayerFunction::Insulation
        ) {
            return d;
        }
        d += l.thickness;
    }
    0.0
}

/// Where `w` lies in its roof; none off a sloped face (a roof window)
/// or off the roof (a rooflight, which takes a level face too).
pub fn place(model: &Model, w: &RoofWindow) -> Option<Place> {
    let e = model.get(w.roof)?;
    let ElementKind::Roof(r) = &e.kind else {
        return None;
    };
    let f = face_at(r, w.at)?;
    let s = w.series();
    // a rooflight or a sun tunnel rests on the roof's top
    let kerbed = s.is_some_and(|s| s.kind.on_top());
    let mut grad = f.g.length();
    let up = if grad >= 1e-3 {
        f.g / grad
    } else if kerbed {
        grad = 0.0;
        DVec2::from_angle(w.angle)
    } else {
        return None;
    };
    let cos = 1.0 / (1.0 + grad * grad).sqrt();
    let base = r.base(model);
    let under_c = base + f.z(w.at);
    let tv = r.vertical_thickness();
    let top_c = under_c + tv;
    if kerbed {
        // a rooflight: on its kerb on the roof's top
        let s = s?;
        let z = s.size(&w.size);
        let kerb = s.kerb.unwrap_or(0.0);
        let pitch = grad.atan().to_degrees();
        let wedge = match (s.wedge_below, z.and_then(|z| z.wedge)) {
            (Some(below), Some([lo, hi])) if pitch < below - 1e-6 => {
                Some((lo / 1000.0, hi / 1000.0))
            }
            _ => None,
        };
        let body = z.and_then(|z| z.height).unwrap_or(0.0) / 1000.0;
        let h = w.length / 2.0 * cos;
        let wedge_top = wedge.map_or(0.0, |(a, b)| a.max(b));
        return Some(Place {
            up,
            across: up.perp(),
            grad,
            pitch,
            s0: -h,
            s1: h,
            top_c,
            under_c,
            plane_c: top_c,
            rise: (kerb + wedge_top + body) / cos,
            at: w.at,
            kerb,
            wedge,
            body,
        });
    }
    let plane_c = top_c - above_structure(model, e, r) / cos;
    let offset = w
        .series()
        .and_then(|s| s.depth(&w.depth))
        .map_or(0.0, |d| d.offset);
    let h = w.length / 2.0 * cos;
    Some(Place {
        up,
        across: up.perp(),
        grad,
        pitch: grad.atan().to_degrees(),
        s0: -h,
        s1: h,
        top_c,
        under_c,
        plane_c,
        rise: offset / cos,
        at: w.at,
        kerb: 0.0,
        wedge: None,
        body: 0.0,
    })
}

/// Its frame's outline in plan, counter-clockwise from the bottom left.
pub fn outline(p: &Place, w: &RoofWindow) -> Vec<DVec2> {
    let t = w.width / 2.0;
    vec![
        p.point(p.s0, -t),
        p.point(p.s0, t),
        p.point(p.s1, t),
        p.point(p.s1, -t),
    ]
}

/// What it cuts out of its roof's build-up, as boxes upright in plan
/// (an outline, from, to): the frame's outline all through, and under
/// the window's plane at its head on up the slope to where a level
/// lining from its top edge meets the roof's underside (the makers'
/// installation sheets: lower lining plumb, upper lining level). None
/// with no lining: the frame's outline only.
pub fn cuts(model: &Model, w: &RoofWindow) -> Vec<(Vec<DVec2>, f64, f64)> {
    let Some(p) = place(model, w) else {
        return vec![];
    };
    if w.on_top() {
        // a rooflight: its building opening, plumb through the roof; a
        // sun tunnel: its opening in the battens (across, up the slope)
        // or in the flat roof
        let (a, b) = match w.size().and_then(|z| z.opening) {
            Some([a, b]) => (a / 1000.0, b / 1000.0),
            None => w.nominal(),
        };
        let cos = 1.0 / (1.0 + p.grad * p.grad).sqrt();
        let (t, h) = (a / 2.0, b / 2.0 * cos);
        // a sun tunnel's tube goes square to the slope through the
        // build-up, so up the slope in plan as it goes down: the cut
        // reaches to where it leaves the underside
        let reach = match (w.is_tunnel(), model.get(w.roof).map(|e| &e.kind)) {
            (true, Some(ElementKind::Roof(r))) => r.thickness * p.grad * cos,
            _ => 0.0,
        };
        let o = vec![
            p.point(-h, -t),
            p.point(-h, t),
            p.point(h + reach, t),
            p.point(h + reach, -t),
        ];
        let low = o.iter().map(|q| p.under(*q)).fold(f64::MAX, f64::min) - 0.05;
        let high = o.iter().map(|q| p.top(*q)).fold(f64::MIN, f64::max) + 0.05;
        return vec![(o, low, high)];
    }
    let t = w.width / 2.0;
    let rect = |a: f64, b: f64| vec![p.point(a, -t), p.point(a, t), p.point(b, t), p.point(b, -t)];
    let low = p.under(p.point(p.s0, 0.0)) - 0.05;
    let high = p.frame_top(p.point(p.s1, 0.0)) + 0.05;
    let mut out = vec![(rect(p.s0, p.s1), low, high)];
    if !w.no_lining {
        let head = p.point(p.s1, 0.0);
        let zh = p.plane(head);
        let run = (zh - p.under(head)) / p.grad;
        if run > 1e-4 {
            out.push((rect(p.s1 - 1e-4, p.s1 + run + 1e-3), low, zh));
        }
    }
    out
}

/// The windows set in `roof`.
pub fn in_roof(model: &Model, roof: ElementId) -> Vec<(&crate::Element, &RoofWindow)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::RoofWindow(w) if w.roof == roof => Some((e, w)),
            _ => None,
        })
        .collect()
}

/// Every cut the windows of `roof` make in it.
pub fn roof_cuts(model: &Model, roof: ElementId) -> Vec<(Vec<DVec2>, f64, f64)> {
    in_roof(model, roof)
        .into_iter()
        .flat_map(|(_, w)| cuts(model, w))
        .collect()
}

/// The floor under a roof window: the highest level at or below its
/// bottom edge, and its height.
pub fn floor_under(model: &Model, z: f64) -> Option<(ElementId, f64)> {
    model
        .levels()
        .filter(|(_, l)| l.elevation <= z + 1e-6)
        .max_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .map(|(e, l)| (e.id, l.elevation))
}

/// A sun tunnel's tube: square to the roof through its build-up, then
/// plumb down to the ceiling under it (the maker's sections: the rigid
/// tube turns at its elbow under the roof), and the hole in that ceiling
/// for its ring and diffuser.
#[derive(Clone, Debug, PartialEq)]
pub struct Tube {
    /// Its axis: the middle on the roof's top, the elbow under the
    /// roof, its end on the ceiling's face.
    pub top: DVec3,
    pub elbow: DVec3,
    /// None: no ceiling under it.
    pub end: Option<DVec3>,
    /// The tube's diameter and the ceiling hole's, m.
    pub d: f64,
    pub hole: f64,
    /// The slabs and ceilings it goes through to its end, top down.
    pub through: Vec<ElementId>,
    /// From the ceiling's face up to the top of the battens (the roof's
    /// top less its roofing) in the tunnel's middle, m (the maker's
    /// reach of the basic set).
    pub reach: Option<f64>,
}

impl Tube {
    /// Its length along its axis, m.
    pub fn length(&self) -> Option<f64> {
        Some((self.top - self.elbow).length() + (self.elbow - self.end?).length())
    }
}

/// The extensions a sun tunnel needs beyond its basic set: how many of
/// each length of the series (longest first), none within the basic
/// set's reach.
pub fn extensions(s: &Series, reach: f64) -> Vec<(f64, usize)> {
    let Some([_, basic]) = s.reach else {
        return vec![];
    };
    let mut need = reach - basic;
    if need <= 1e-3 || s.extensions.is_empty() {
        return vec![];
    }
    let mut lens = s.extensions.clone();
    lens.sort_by(|a, b| b.total_cmp(a));
    let longest = lens[0];
    let mut out: Vec<(f64, usize)> = vec![];
    let n = (need / longest).floor() as usize;
    if n > 0 {
        out.push((longest, n));
        need -= n as f64 * longest;
    }
    if need > 1e-3 {
        // the shortest that covers the rest, else one more of the longest
        match lens.iter().rev().find(|l| **l + 1e-9 >= need) {
            Some(l) if (*l - longest).abs() > 1e-9 => out.push((*l, 1)),
            _ => match out.first_mut() {
                Some(f) => f.1 += 1,
                None => out.push((longest, 1)),
            },
        }
    }
    out
}

/// Where a sun tunnel's tube runs: none for another kind or off its
/// roof.
pub fn tube(model: &Model, w: &RoofWindow) -> Option<Tube> {
    let s = w.series().filter(|s| s.kind == Kind::Tunnel)?;
    let z = s.size(&w.size)?;
    let p = place(model, w)?;
    let e = model.get(w.roof)?;
    let ElementKind::Roof(r) = &e.kind else {
        return None;
    };
    let top = w.at.extend(p.top(w.at));
    // square to the slope through the build-up, to its underside
    let elbow = top - p.normal() * r.thickness;
    let q = elbow.truncate();
    // the slabs and ceilings under the elbow at its place, top down
    let mut under: Vec<(ElementId, f64, f64, bool)> = vec![];
    for x in model.iter() {
        match &x.kind {
            ElementKind::Slab(sl) => {
                let Some(l) = model.level(sl.level) else {
                    continue;
                };
                if !crate::polygon::contains(&sl.outline(), q) {
                    continue;
                }
                let t = sl.top_at(l.elevation, q);
                under.push((x.id, t - sl.vertical_thickness(), t, true));
            }
            ElementKind::Ceiling(c) => {
                let Some(o) = c.outline(model) else {
                    continue;
                };
                if !crate::polygon::contains(&o, q) {
                    continue;
                }
                let (b, t) = c.span(model);
                under.push((x.id, b, t, false));
            }
            _ => {}
        }
    }
    under.retain(|u| u.2 <= elbow.z + 1e-6);
    under.sort_by(|a, b| b.2.total_cmp(&a.2));
    // the first under it, and the ceilings hung under a slab (a slab
    // further down is the room's floor)
    let mut through = vec![];
    let mut end = None;
    for (i, (id, bottom, _, slab)) in under.iter().enumerate() {
        if i > 0 && *slab {
            break;
        }
        through.push(*id);
        end = Some(*bottom);
    }
    // the top of the battens: the roof's top less its roofing (the first
    // layer of its build-up, on a sloped roof)
    let roofing = if p.grad > 1e-3 {
        crate::assembly::assembly_of(model, e)
            .and_then(|(_, a)| a.layers.first().map(|l| l.thickness))
            .filter(|t| *t < r.thickness)
            .unwrap_or(0.0)
    } else {
        0.0
    };
    let cos = 1.0 / (1.0 + p.grad * p.grad).sqrt();
    let battens = p.top(w.at) - roofing / cos;
    let mm = |v: Option<f64>| v.unwrap_or(0.0) / 1000.0;
    Some(Tube {
        top,
        elbow,
        end: end.map(|z| q.extend(z)),
        d: mm(z.tube),
        hole: mm(z.ceiling_hole).max(mm(z.tube)),
        through,
        reach: end.map(|z| battens - z),
    })
}

/// A circle's outline in plan, counter-clockwise.
pub fn circle(at: DVec2, d: f64) -> Vec<DVec2> {
    const N: usize = 32;
    (0..N)
        .map(|i| at + DVec2::from_angle(std::f64::consts::TAU * i as f64 / N as f64) * (d / 2.0))
        .collect()
}

/// The holes the sun tunnels make in slab or ceiling `host`: each a
/// circle of its ceiling hole.
pub fn tunnel_holes(model: &Model, host: ElementId) -> Vec<Vec<DVec2>> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::RoofWindow(w) => Some(w),
            _ => None,
        })
        .filter(|w| w.is_tunnel())
        .filter_map(|w| tube(model, w))
        .filter(|t| t.through.contains(&host))
        .map(|t| circle(t.elbow.truncate(), t.hole))
        .collect()
}

/// What is wrong with where a roof window is set, as English messages
/// the app translates: a pitch out of the series' range, edges outside
/// the makers' installation heights, a frame off its face.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Check {
    pub pitch: f64,
    /// Its frame's bottom and top edges above the floor under it, m.
    pub bottom: Option<f64>,
    pub top: Option<f64>,
    pub problems: Vec<String>,
    /// What is worth knowing but not wrong.
    pub notes: Vec<String>,
    /// The rafters it meets.
    pub rafters: Rafters,
}

pub fn check(model: &Model, w: &RoofWindow) -> Check {
    let mut c = Check::default();
    let Some(s) = w.series() else {
        c.problems.push("Unknown roof window series".into());
        return c;
    };
    let Some(p) = place(model, w) else {
        c.problems.push(if s.kind.on_kerb() {
            "A rooflight must lie on its roof".into()
        } else {
            "A roof window must lie on a sloped face of its roof".into()
        });
        return c;
    };
    c.pitch = p.pitch;
    if !s.glazing(&w.glazing).is_some_and(|g| g.made_in(&w.size)) {
        c.problems
            .push("The maker does not make this glazing in this size".into());
    }
    if p.wedge.is_some() {
        c.notes.push(format!(
            "Roof flatter than {:.0}°: the window sits on the maker's wedge adapter so its glazing falls",
            s.wedge_below.unwrap_or(0.0)
        ));
    }
    if p.pitch < s.pitch[0] - 1e-6 || p.pitch > s.pitch[1] + 1e-6 {
        c.problems.push(format!(
            "Roof pitch {:.1}° is outside the window's range {}",
            p.pitch,
            s.pitch_range()
        ));
    }
    // the whole frame on its face
    if let Some(ElementKind::Roof(r)) = model.get(w.roof).map(|e| &e.kind) {
        if let Some(f) = face_at(r, w.at) {
            if !outline(&p, w)
                .iter()
                .all(|q| crate::polygon::contains(&f.outline, *q))
            {
                c.problems
                    .push("The window reaches past its roof face".into());
            }
        }
    }
    let lo = p.point(p.s0, 0.0);
    let hi = p.point(p.s1, 0.0);
    let (zb, zt) = (p.plane(lo), p.plane(hi));
    if let (Some(range), Some((_, floor))) = (s.bottom, floor_under(model, zb)) {
        let (b, t) = (zb - floor, zt - floor);
        c.bottom = Some(b);
        c.top = Some(t);
        if b < range[0] - 1e-3 || b > range[1] + 1e-3 {
            c.problems.push(format!(
                "Bottom edge {:.2} m above the floor; the maker sets it {:.2}–{:.2} m",
                b, range[0], range[1]
            ));
        }
        match s.top {
            [Some(a), Some(z)] if t < a - 1e-3 || t > z + 1e-3 => c.problems.push(format!(
                "Top edge {:.2} m above the floor; the maker sets it {:.2}–{:.2} m",
                t, a, z
            )),
            [Some(a), None] if t < a - 1e-3 => c.problems.push(format!(
                "Top edge {:.2} m above the floor; the maker sets it at least {:.2} m",
                t, a
            )),
            _ => {}
        }
    }
    // the rafters it meets: none through its frame, and the clear gap
    // between those either side the window's width plus the maker's
    // allowance
    let r = rafters(model, w);
    if !r.through.is_empty() {
        c.problems.push(format!(
            "{} rafters run through the frame: they need trimmers",
            r.through.len()
        ));
    }
    if let Some(gap) = r
        .gap
        .filter(|_| !s.kind.on_kerb() && s.rafter_gap != [0.0, 0.0])
    {
        let (lo, hi) = (w.width + s.rafter_gap[0], w.width + s.rafter_gap[1]);
        if gap < lo - 1e-3 {
            c.problems.push(format!(
                "Clear gap between the rafters {:.3} m; the window needs {:.3}–{:.3} m",
                gap, lo, hi
            ));
        } else if gap > hi + 1e-3 {
            c.notes.push(format!(
                "Clear gap between the rafters {:.3} m is wider than {:.3}–{:.3} m: pack the frame out at the sides",
                gap, lo, hi
            ));
        }
    }
    c.rafters = r;
    if s.kind == Kind::Tunnel {
        tunnel_check(model, w, s, &mut c);
    }
    if let Some(limit) = crate::joinery::over_requirement(&w.performance(), false) {
        c.problems.push(format!(
            "Uw {:.2} is over the project's requirement {:.2} W/(m²K)",
            w.performance().uw.unwrap_or(0.0),
            limit
        ));
    }
    c
}

/// A sun tunnel's checks: a ceiling for its tube to end in, the basic
/// set's reach from the ceiling up to the battens (the maker's EPD), the
/// extensions it needs and the longest tube the maker allows.
fn tunnel_check(model: &Model, w: &RoofWindow, s: &Series, c: &mut Check) {
    let Some(t) = tube(model, w) else {
        return;
    };
    let Some(reach) = t.reach else {
        c.problems
            .push("No ceiling under the sun tunnel for its tube to end in".into());
        return;
    };
    if let Some([lo, hi]) = s.reach {
        if reach < lo - 1e-3 {
            c.problems.push(format!(
                "Ceiling {:.2} m under the battens; the sun tunnel needs at least {:.2} m",
                reach, lo
            ));
        } else if reach <= hi + 1e-3 {
            c.notes.push(format!(
                "Ceiling {:.2} m under the battens: the basic set reaches {:.2}–{:.2} m",
                reach, lo, hi
            ));
        } else {
            let ext = extensions(s, reach);
            let words: Vec<String> = ext
                .iter()
                .map(|(l, n)| format!("{n}× {:.0} mm", l * 1000.0))
                .collect();
            c.notes.push(format!(
                "Ceiling {:.2} m under the battens: tube extensions {}",
                reach,
                words.join(" + ")
            ));
            let added: f64 = ext.iter().map(|(l, n)| l * *n as f64).sum();
            if let (Some([_, basic]), Some(max)) = (s.tube_length, s.tube_max) {
                if basic + added > max + 1e-3 {
                    c.problems.push(format!(
                        "The tube would be {:.2} m long; the maker allows at most {:.2} m",
                        basic + added,
                        max
                    ));
                }
            }
        }
    }
}

/// The rafters a roof window's frame meets, and the clear gap of those
/// either side of it (George: "správne začistiť"; the makers: the clear
/// gap is the window's width plus a little, else trimmers).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rafters {
    /// Rafters running through the frame: trimmers needed.
    pub through: Vec<ElementId>,
    /// The clear gap between the nearest rafters either side, m.
    pub gap: Option<f64>,
}

pub fn rafters(model: &Model, w: &RoofWindow) -> Rafters {
    let mut out = Rafters::default();
    let Some(p) = place(model, w) else {
        return out;
    };
    // a sun tunnel's frame lies on the battens over its opening, which
    // is all a rafter must keep out of
    let half = match w.size().and_then(|z| z.opening).filter(|_| w.is_tunnel()) {
        Some([a, _]) => a / 2000.0,
        None => w.width / 2.0,
    };
    let (mut left, mut right): (Option<f64>, Option<f64>) = (None, None);
    for e in model.iter() {
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        let Some(f) = crate::framing::of(e) else {
            continue;
        };
        if f.role != crate::framing::Role::Rafter {
            continue;
        }
        let (a, z) = (b.start, b.end);
        let d = z - a;
        // a rafter along this slope: square to the across direction
        if d.length() < 1e-6 || d.normalize().dot(p.across).abs() > 0.05 {
            continue;
        }
        // where it runs past the window's middle height
        let k = (p.at - a).dot(d) / d.length_squared();
        if !(-0.01..=1.01).contains(&k) {
            continue;
        }
        let t = (a - p.at).dot(p.across);
        let bw = b.width;
        if t.abs() < half + bw / 2.0 - 1e-6 {
            out.through.push(e.id);
        } else if t > 0.0 {
            let inner = t - bw / 2.0;
            right = Some(right.map_or(inner, |r: f64| r.min(inner)));
        } else {
            let inner = -t - bw / 2.0;
            left = Some(left.map_or(inner, |l: f64| l.min(inner)));
        }
    }
    if let (Some(l), Some(r)) = (left, right) {
        out.gap = Some(l + r);
    }
    out
}

/// The kind of window in the list's words: "Kyvné strešné okno, drevené,
/// biely polyuretánový lak, ovládanie hore" (`tr` translates each word).
pub fn execution(w: &RoofWindow, tr: impl Fn(&str) -> String) -> String {
    let Some(s) = w.series() else {
        return tr("Roof window");
    };
    let words = s.words();
    if s.kind == Kind::Tunnel {
        // "Svetlovod s pevným tubusom Ø 350 mm"
        let mut out = tr("Sun tunnel");
        if !s.glass_words.is_empty() {
            out.push_str(&format!(" {}", tr(&s.glass_words)));
        }
        if let Some(d) = w.size().and_then(|z| z.tube) {
            out.push_str(&format!(" Ø {d:.0} mm"));
        }
        return out;
    }
    if s.kind.on_kerb() {
        // "Strešný svetlík s rovným zasklením, neotváravý, plast (PVC),
        // biely"
        let lower = |t: String| {
            let mut c = t.chars();
            c.next()
                .map(|f| f.to_lowercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        };
        let mut out = tr("Rooflight");
        if !s.glass_words.is_empty() {
            out.push_str(&format!(" {}", tr(&s.glass_words)));
        }
        out.push_str(&format!(", {}", lower(tr(s.opening.label()))));
        // its finish is in the list's own column; here its frame, as the
        // maker's specification gives it
        if s.finish == Finish::Pvc {
            out.push_str(&format!(", {}", tr("frame of multi-chamber PVC profiles")));
        }
        return out;
    }
    let mut out = format!(
        "{} {}",
        tr(words[0]),
        tr(if s.kind.on_kerb() {
            "rooflight"
        } else {
            "roof window"
        })
        .to_lowercase()
    );
    if !s.glass_words.is_empty() {
        out.push_str(&format!(" {}", tr(&s.glass_words)));
    }
    for w in &words[1..] {
        out.push_str(&format!(", {}", tr(w)));
    }
    out
}

/// The glazing in the list's words: "Zasklenie: trojsklo, kryptón
/// (6,8 – 12 Kr – 3 – 12 Kr – 4), Ug 0,4, Uw 0,83 W/(m²K), g 0,44, τv 0,62,
/// Rw 38 dB".
pub fn glazing_words(w: &RoofWindow, tr: impl Fn(&str) -> String) -> String {
    let Some(g) = w.glazing() else {
        return String::new();
    };
    let p = w.performance();
    let num = |v: f64, d: usize| format!("{v:.d$}").replace('.', ",");
    let mut parts = vec![];
    if g.words.is_empty() && g.build.is_empty() {
        // nothing the maker gives of it
        if g.urc.is_none() && g.tv.is_none() && g.rw.is_none() && p.uw.is_none() {
            return String::new();
        }
    }
    let mut head = format!("{}: {}", tr("Glazing"), g.words);
    if !g.build.is_empty() {
        // a maker's "6H-18-4HT-18-44.2T" spaced so a list's column wraps it
        let build = if g.build.contains(' ') {
            g.build.clone()
        } else {
            g.build.replace('-', " – ")
        };
        head.push_str(&format!(" ({build})"));
    }
    parts.push(head);
    if let Some(u) = g.ug {
        parts.push(format!("Ug {}", num(u, 1)));
    }
    if let Some(u) = p.uw {
        parts.push(format!("Uw {} W/(m²K)", num(u, 2)));
    }
    if let Some(u) = g.urc {
        // a sun tunnel's U as the maker declares it (EN 1873)
        let sym = if w.is_tunnel() { "U" } else { "Urc" };
        parts.push(format!("{sym} {} W/(m²K)", num(u, 2)));
    }
    if let Some(v) = p.g {
        parts.push(format!("g {}", num(v, 2)));
    }
    if let Some(v) = p.tv {
        parts.push(format!("τv {}", num(v, 2)));
    }
    if let Some(v) = p.rw {
        parts.push(format!("Rw {} dB", num(v, 0)));
    }
    parts.join(", ")
}

/// Its line in the take-off: its kind, size and glazing, "Kyvné strešné
/// okno, drevené, … – 780 × 1178 mm, Uw 1,10 W/(m²K)".
pub fn takeoff_label(model: &Model, w: &RoofWindow) -> String {
    let tr = crate::words::tr;
    let (a, b) = w.nominal();
    let mut s = format!(
        "{} – {:.0} × {:.0} mm",
        execution(w, tr),
        a * 1000.0,
        b * 1000.0
    );
    if let Some(u) = w.performance().uw {
        s.push_str(&format!(
            ", Uw {} W/(m²K)",
            format!("{u:.2}").replace('.', ",")
        ));
    }
    if let Some(f) = w.series().and_then(|s| s.flashing(&w.flashing)) {
        s.push_str(&format!(", {}", tr(f.label())));
    }
    // a sun tunnel's tube extensions, each to be priced
    if let (Some(sr), Some(r)) = (w.series(), tube(model, w).and_then(|t| t.reach)) {
        let ext = extensions(sr, r);
        if !ext.is_empty() {
            let words: Vec<String> = ext
                .iter()
                .map(|(l, n)| format!("{n}× {:.0} mm", l * 1000.0))
                .collect();
            s.push_str(&format!(
                ", {} {}",
                tr("tube extensions"),
                words.join(" + ")
            ));
        }
    }
    s
}

/// Its flashing and lining in the list's words.
pub fn note_words(model: &Model, w: &RoofWindow, tr: impl Fn(&str) -> String) -> String {
    let Some(s) = w.series() else {
        return String::new();
    };
    let mut parts = vec![];
    if s.kind == Kind::Tunnel {
        // a sun tunnel: its flashing, its frame's outside, its tube down
        // to the ceiling and the hole there
        if let Some(f) = s.flashing(&w.flashing) {
            let mut t = tr(f.label());
            if let Some(mm) = f.max_profile_mm {
                t.push_str(&format!(" {} {mm:.0} mm", tr("profile up to")));
            }
            parts.push(t);
        }
        parts.push(format!(
            "{} {:.0} × {:.0} mm",
            tr("frame outside"),
            w.width * 1000.0,
            w.length * 1000.0
        ));
        if let Some(t) = tube(model, w) {
            if let Some(l) = t.length() {
                parts.push(format!("{} {:.2} m", tr("tube length about"), l).replace('.', ","));
            }
            if let Some(r) = t.reach {
                let ext = extensions(s, r);
                if !ext.is_empty() {
                    let words: Vec<String> = ext
                        .iter()
                        .map(|(l, n)| format!("{n}× {:.0} mm", l * 1000.0))
                        .collect();
                    parts.push(format!("{} {}", tr("tube extensions"), words.join(" + ")));
                }
                parts.push(format!(
                    "{} Ø {:.0} mm",
                    tr("ceiling ring in a hole"),
                    t.hole * 1000.0
                ));
            }
        }
        return parts.join(", ");
    }
    if s.kind.on_kerb() {
        // a rooflight: its frame's outside, its kerb, its wedge
        parts.push(format!(
            "{} {:.0} × {:.0} mm",
            tr("frame outside"),
            w.width * 1000.0,
            w.length * 1000.0
        ));
        if let Some(k) = s.kerb {
            parts.push(format!(
                "{} {:.0} mm",
                tr("on an insulated kerb"),
                k * 1000.0
            ));
        }
        if place(model, w).is_some_and(|p| p.wedge.is_some()) {
            parts.push(tr("on a wedge adapter so its glazing falls"));
        }
        if !w.no_lining {
            parts.push(tr("inner lining plumb all round"));
        }
        return parts.join(", ");
    }
    if let Some(f) = s.flashing(&w.flashing) {
        let mut t = tr(f.label());
        if let Some(mm) = f.max_profile_mm {
            t.push_str(&format!(" {} {mm:.0} mm", tr("profile up to")));
        }
        parts.push(t);
    }
    // its cladding is in the finish's column
    if w.thermo {
        parts.push(tr("insulating frame and collar round the window"));
    }
    if !w.no_lining {
        parts.push(tr("inner lining: lower plumb, upper level"));
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Element, Level, Roof, RoofShape, Transaction};

    fn model_with_roof(pitch: f64) -> (Model, ElementId, ElementId) {
        let mut m = Model::new();
        use crate::{Assembly, AssemblyUse, Layer, LayerFunction};
        let asm = Element::new(
            "Strecha",
            ElementKind::Assembly(Assembly::new(
                AssemblyUse::Roof,
                vec![
                    Layer::new(LayerFunction::Finish, None, 0.06),
                    Layer::new(LayerFunction::AirGap, None, 0.05),
                    Layer::new(LayerFunction::Structure, None, 0.18),
                    Layer::new(LayerFunction::Finish, None, 0.0125),
                ],
            )),
        );
        let aid = asm.id;
        let level = Element::new(
            "Podkrovie",
            ElementKind::Level(Level {
                elevation: 3.0,
                height: 3.0,
            }),
        );
        let lid = level.id;
        let mut r = Roof::new(
            lid,
            crate::polygon::rectangle(DVec2::ZERO, DVec2::new(10.0, 8.0)),
            if pitch > 0.0 {
                RoofShape::Gable
            } else {
                RoofShape::Flat
            },
        );
        r.pitch = if pitch > 0.0 { pitch } else { 30.0 };
        r.assembly = Some(aid);
        r.overhang = 0.0;
        r.thickness = 0.3025;
        let roof = Element::new("Strecha", ElementKind::Roof(r));
        let rid = roof.id;
        Transaction::new("t")
            .insert(asm)
            .insert(level)
            .insert(roof)
            .apply(&mut m)
            .unwrap();
        (m, lid, rid)
    }

    #[test]
    fn the_catalogue_reads_and_every_series_has_sizes_and_glazing() {
        let c = catalogue();
        assert!(c.len() >= 8);
        for s in c {
            assert!(!s.sizes.is_empty(), "{}", s.id);
            assert!(!s.glazings.is_empty(), "{}", s.id);
            if s.kind.on_kerb() {
                // rooflights: flat and low roofs, every size with its
                // building opening, glazing, kerb and frame or dome height
                assert!(s.pitch[0] == 0.0 && s.pitch[1] <= 15.0, "{}", s.id);
                assert!(s.kerb.is_some(), "{}", s.id);
                for z in &s.sizes {
                    assert!(z.opening.is_some() && z.glass.is_some() && z.height.is_some());
                    assert!(
                        s.glazings_in(&z.code).next().is_some(),
                        "{} {}",
                        s.id,
                        z.code
                    );
                }
            } else if s.kind == Kind::Tunnel {
                // sun tunnels: every size with its tube, its opening and
                // its ceiling hole
                for z in &s.sizes {
                    assert!(z.tube.is_some() && z.opening.is_some() && z.ceiling_hole.is_some());
                }
            } else {
                assert!(s.pitch[0] >= 15.0 && s.pitch[1] <= 90.0, "{}", s.id);
            }
            assert!(!s.source.is_empty());
        }
        // only the four-pane thermo window meets Uw ≤ 0,60
        let meets: Vec<_> = c
            .iter()
            .flat_map(|s| s.glazings.iter().map(move |g| (s, g)))
            .filter(|(_, g)| g.uw.is_some_and(|u| u <= 0.6))
            .collect();
        assert_eq!(meets.len(), 1);
        assert_eq!(meets[0].1.code, "U8");
    }

    #[test]
    fn a_window_lies_on_its_slope_and_cuts_a_level_head() {
        let (m, _, rid) = model_with_roof(40.0);
        let s = &catalogue()[0];
        let z = &s.sizes[5];
        // on the slope rising from y = 0 (gable along the long edge)
        let ElementKind::Roof(r) = &m.get(rid).unwrap().kind else {
            unreachable!()
        };
        let at = r
            .faces()
            .iter()
            .find(|f| f.g.length() > 0.1)
            .map(|f| f.outline.iter().copied().sum::<DVec2>() / f.outline.len() as f64)
            .unwrap();
        let w = RoofWindow::new(&m, rid, at, &s.id, &z.code).unwrap();
        let p = place(&m, &w).unwrap();
        assert!((p.pitch - 40.0).abs() < 1e-6);
        // the plan length is the frame's times the cosine
        let o = outline(&p, &w);
        let along = (o[3] - o[0]).length();
        assert!((along - w.length * 40f64.to_radians().cos()).abs() < 1e-9);
        let cuts = cuts(&m, &w);
        assert_eq!(cuts.len(), 2);
        // the head's box ends at the plane's height at the top edge
        let head = p.point(p.s1, 0.0);
        assert!((cuts[1].2 - p.plane(head)).abs() < 1e-9);
        // with a pitch of 40° the bottom edge is lower than the top
        let c = check(&m, &w);
        assert!(c.bottom.unwrap() < c.top.unwrap());
    }

    #[test]
    fn a_sun_tunnels_extensions_cover_what_the_basic_set_does_not_reach() {
        let s = series("tunnel-tiles-v").unwrap();
        assert!(extensions(s, 0.5).is_empty());
        assert_eq!(extensions(s, 1.5), vec![(0.62, 1)]);
        assert_eq!(extensions(s, 2.2), vec![(1.24, 1), (0.62, 1)]);
        assert_eq!(extensions(s, 2.9), vec![(1.24, 2)]);
        // the flat roof's has no reach from the maker: none worked out
        assert!(extensions(series("tunnel-flat-v").unwrap(), 3.0).is_empty());
    }

    #[test]
    fn a_sun_tunnel_runs_down_to_the_ceiling_and_cuts_its_hole() {
        let (mut m, lid, rid) = model_with_roof(40.0);
        let ElementKind::Roof(r) = &m.get(rid).unwrap().kind else {
            unreachable!()
        };
        let at = r
            .faces()
            .iter()
            .find(|f| f.g.length() > 0.1)
            .map(|f| f.outline.iter().copied().sum::<DVec2>() / f.outline.len() as f64)
            .unwrap();
        let w = RoofWindow::new(&m, rid, at, "tunnel-tiles-v", "0K14").unwrap();
        assert!(w.is_tunnel() && !w.on_kerb() && w.on_top());
        // no ceiling under it yet
        assert!(check(&m, &w)
            .problems
            .iter()
            .any(|p| p.starts_with("No ceiling")));
        // a ceiling slab 1,5 m under the roof's underside there
        let p = place(&m, &w).unwrap();
        let mut slab = crate::Slab::new(
            lid,
            crate::polygon::rectangle(DVec2::ZERO, DVec2::new(10.0, 8.0)),
            0.25,
        );
        slab.top_offset = p.under(at) - 3.0 - 1.5;
        let se = crate::Element::new("Strop", ElementKind::Slab(slab));
        let sid = se.id;
        let we = crate::Element::new("Svetlovod", ElementKind::RoofWindow(w.clone()));
        Transaction::new("t")
            .insert(se)
            .insert(we)
            .apply(&mut m)
            .unwrap();
        let t = tube(&m, &w).unwrap();
        assert_eq!(t.through, vec![sid]);
        let end = t.end.unwrap();
        assert!((end.z - (p.under(at) - 1.5 - 0.25)).abs() < 1e-9);
        assert!((t.d - 0.35).abs() < 1e-9 && (t.hole - 0.41).abs() < 1e-9);
        // square to the slope through the roof, so up the slope in plan
        assert!((t.elbow.truncate() - at).dot(p.up) > 0.1);
        // the ceiling's hole: a circle of the ring's size in the slab
        let holes = crate::slab::holes_of(&m, m.get(sid).unwrap());
        assert_eq!(holes.len(), 1);
        let d = holes[0]
            .iter()
            .map(|q| q.distance(end.truncate()))
            .fold(0.0, f64::max);
        assert!((d - 0.205).abs() < 1e-6);
        // more than the basic set reaches: extensions told and priced
        let c = check(&m, &w);
        assert!(c.problems.is_empty(), "{:?}", c.problems);
        assert!(t.reach.unwrap() > 0.9);
        assert!(c.notes.iter().any(|n| n.contains("tube extensions")));
        assert!(takeoff_label(&m, &w).contains("tube extensions"));
        // its roof opening reaches up the slope to where the tube leaves
        // the underside
        let cut = &cuts(&m, &w)[0];
        let far = cut
            .0
            .iter()
            .map(|q| (*q - at).dot(p.up))
            .fold(f64::MIN, f64::max);
        assert!(far > 0.45 / 2.0 * 40f64.to_radians().cos() + 0.1);
        // a "světlovod" in the data standard
        let e = crate::Element::new("Svetlovod", ElementKind::RoofWindow(w.clone()));
        assert_eq!(
            crate::dss::auto_class(&m, &e).map(|c| c.code),
            Some("QQA004")
        );
        // a steep roof is past its range
        let (m2, _, rid2) = model_with_roof(65.0);
        let ElementKind::Roof(r2) = &m2.get(rid2).unwrap().kind else {
            unreachable!()
        };
        let at2 = r2
            .faces()
            .iter()
            .find(|f| f.g.length() > 0.1)
            .map(|f| f.outline.iter().copied().sum::<DVec2>() / f.outline.len() as f64)
            .unwrap();
        let w2 = RoofWindow::new(&m2, rid2, at2, "tunnel-tiles-v", "0K14").unwrap();
        assert!(check(&m2, &w2)
            .problems
            .iter()
            .any(|p| p.starts_with("Roof pitch")));
    }

    #[test]
    fn a_flat_roofs_sun_tunnel_goes_straight_down() {
        let (m, _, rid) = model_with_roof(0.0);
        let w = RoofWindow::new(&m, rid, DVec2::new(5.0, 4.0), "tunnel-flat-v", "0K14").unwrap();
        let p = place(&m, &w).unwrap();
        assert!(p.pitch.abs() < 1e-9);
        let t = tube(&m, &w).unwrap();
        assert!((t.elbow.truncate() - w.at).length() < 1e-9);
        // its opening in the roof, 400 × 400 mm
        let cut = &cuts(&m, &w)[0];
        let span = cut.0.iter().map(|q| (q.x - 5.0).abs()).fold(0.0, f64::max);
        assert!((span - 0.2).abs() < 1e-9);
    }

    #[test]
    fn a_flat_roof_takes_no_roof_window() {
        let (m, _, rid) = model_with_roof(0.0);
        let s = &catalogue()[0];
        let w = RoofWindow::new(&m, rid, DVec2::new(5.0, 4.0), &s.id, &s.sizes[0].code).unwrap();
        assert!(place(&m, &w).is_none());
        assert!(!check(&m, &w).problems.is_empty());
    }

    #[test]
    fn a_rooflight_sits_on_its_kerb_on_a_flat_roof_and_cuts_its_opening() {
        let (m, _, rid) = model_with_roof(0.0);
        let mut w = RoofWindow::new(&m, rid, DVec2::new(5.0, 4.0), "flat-fixed-b", "02K").unwrap();
        // named by its building opening 600 × 900, its frame 820 × 1120
        assert_eq!(w.nominal(), (0.6, 0.9));
        assert!((w.width - 0.82).abs() < 1e-9 && (w.length - 1.12).abs() < 1e-9);
        let p = place(&m, &w).unwrap();
        assert_eq!(p.pitch, 0.0);
        // a level roof: on the wedge adapter, 20 → 79 mm
        assert_eq!(p.wedge, Some((0.02, 0.079)));
        assert!((p.kerb - 0.15).abs() < 1e-9 && (p.body - 0.191).abs() < 1e-9);
        // the opening cut plumb through the roof, 600 × 900
        let c = cuts(&m, &w);
        assert_eq!(c.len(), 1);
        let o = &c[0].0;
        assert!(((o[1] - o[0]).length() - 0.6).abs() < 1e-9);
        assert!(((o[2] - o[1]).length() - 0.9).abs() < 1e-9);
        let k = check(&m, &w);
        assert!(k.bottom.is_none(), "no installation height");
        assert!(k.notes.iter().any(|n| n.contains("wedge")));
        // Uw 0,70 over the project's 0,60 is told
        assert!(
            k.problems.iter().any(|p| p.starts_with("Uw")),
            "{:?}",
            k.problems
        );
        // a quadruple glazing not made in 31K: the size takes the triple
        w.set_series("flat-electric-b");
        w.glazing = "DU8".into();
        assert!(w.set_size("31K"));
        assert_eq!(w.glazing, "DU6");
        // a rooflight is a "světlík" in the data standard, a roof window
        // an "okno"
        let e = crate::Element::new("Svetlík", ElementKind::RoofWindow(w.clone()));
        assert_eq!(
            crate::dss::auto_class(&m, &e).map(|c| c.code),
            Some("QQA003")
        );
        let s = &catalogue()[0];
        let pitched =
            RoofWindow::new(&m, rid, DVec2::new(5.0, 4.0), &s.id, &s.sizes[0].code).unwrap();
        let e = crate::Element::new("Okno", ElementKind::RoofWindow(pitched));
        assert_eq!(
            crate::dss::auto_class(&m, &e).map(|c| c.code),
            Some("QQA002")
        );
        // turned with the roof on a level face
        w.angle = std::f64::consts::FRAC_PI_2;
        let p = place(&m, &w).unwrap();
        assert!((p.up - DVec2::Y).length() < 1e-9);
    }

    #[test]
    fn a_rooflight_on_a_low_slope_follows_it_and_a_steep_one_is_told() {
        let (m, _, rid) = model_with_roof(10.0);
        let ElementKind::Roof(r) = &m.get(rid).unwrap().kind else {
            unreachable!()
        };
        let at = r
            .faces()
            .iter()
            .find(|f| f.g.length() > 0.1)
            .map(|f| f.outline.iter().copied().sum::<DVec2>() / f.outline.len() as f64)
            .unwrap();
        let w = RoofWindow::new(&m, rid, at, "dome-electric-b", "08K").unwrap();
        let p = place(&m, &w).unwrap();
        assert!((p.pitch - 10.0).abs() < 1e-6);
        assert!(p.wedge.is_none());
        assert!((p.body - 0.432).abs() < 1e-9);
        assert!(check(&m, &w)
            .problems
            .iter()
            .all(|q| !q.starts_with("Roof pitch")));
        let (m, _, rid) = model_with_roof(30.0);
        let w = RoofWindow::new(&m, rid, at, "dome-electric-b", "08K").unwrap();
        assert!(check(&m, &w)
            .problems
            .iter()
            .any(|q| q.starts_with("Roof pitch")));
    }

    #[test]
    fn the_band_leaves_the_effective_glazing() {
        let (m, _, rid) = model_with_roof(40.0);
        let s = series("pivot-wood-pu-top-a").unwrap();
        let w = RoofWindow::new(&m, rid, DVec2::new(5.0, 2.0), &s.id, "CK02").unwrap();
        let b = w.band();
        assert!((b - 0.0896).abs() < 0.002, "{b}");
    }
}
