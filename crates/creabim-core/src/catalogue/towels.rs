//! KORADO KORALUX LINEAR CLASSIC-M bathroom towel radiators (KLCM):
//! horizontal steel tubes Ø 20 mm between two upright steel profiles
//! 40 × 30 mm, connected from below in the middle at 50 mm spacing,
//! G 1/2" inside, 110 °C and 1.0 MPa at most. The sizes, outputs,
//! exponents, mass, water content and the most an electric heating
//! element may give are KORADO's (technical price list KORALUX, p. 10
//! and p. 22, saved in the project files as korado/koralux-cennik-str10
//! and -str22).
//!
//! Each is fitted as George asked: on the underfloor heating's water as
//! a supplement, with KORADO's ARMATURA HM (valve, lockshield and
//! thermostatic head in one, Z-D040 straight, white) under its middle
//! connection, and an EL07 electric heating element with its own
//! temperature regulator (Z-KT7R-…-10, white, 230 V, IP44) of the most
//! the size allows, for drying towels in summer, off a socket.
//!
//! KORADO's sheets give no count of the tubes; they are drawn evenly
//! spaced.

use super::radiators::cm;
use super::{appliance_white, cuboid, cylinder, metal, rrect, soft_box, v2, v3, Build};
use crate::objects::{CatalogueObject, Mount, ObjectCategory, Supply};

/// One size: H, L mm; output at 75/65/20 °C W; exponent n; mass kg;
/// water l; the most an electric element may give, W.
struct Size {
    h: u32,
    l: u32,
    qn: f64,
    n: f64,
    mass: f64,
    water: f64,
    el_max: u32,
}

const fn s(h: u32, l: u32, qn: f64, n: f64, mass: f64, water: f64, el_max: u32) -> Size {
    Size {
        h,
        l,
        qn,
        n,
        mass,
        water,
        el_max,
    }
}

/// KORADO, KORALUX LINEAR CLASSIC (-M), technical price list p. 22.
const SIZES: [Size; 20] = [
    s(700, 450, 255.0, 1.2309, 4.4, 2.5, 200),
    s(700, 500, 280.0, 1.2293, 4.7, 2.7, 200),
    s(700, 600, 329.0, 1.2260, 5.4, 3.0, 300),
    s(700, 750, 400.0, 1.2211, 6.3, 3.5, 300),
    s(900, 450, 333.0, 1.2392, 5.9, 3.4, 300),
    s(900, 500, 365.0, 1.2374, 6.3, 3.6, 300),
    s(900, 600, 429.0, 1.2340, 7.2, 4.0, 400),
    s(900, 750, 522.0, 1.2288, 8.5, 4.7, 500),
    s(1220, 450, 462.0, 1.2524, 7.9, 4.5, 400),
    s(1220, 500, 507.0, 1.2505, 8.4, 4.8, 500),
    s(1220, 600, 596.0, 1.2468, 9.6, 5.4, 500),
    s(1220, 750, 726.0, 1.2412, 11.3, 6.3, 700),
    s(1500, 450, 581.0, 1.2514, 9.9, 5.7, 500),
    s(1500, 500, 638.0, 1.2501, 10.6, 6.1, 600),
    s(1500, 600, 750.0, 1.2474, 12.1, 6.9, 700),
    s(1500, 750, 913.0, 1.2433, 14.3, 8.0, 800),
    s(1820, 450, 725.0, 1.2503, 11.9, 6.8, 600),
    s(1820, 500, 795.0, 1.2496, 12.8, 7.3, 700),
    s(1820, 600, 934.0, 1.2481, 14.5, 8.2, 800),
    s(1820, 750, 1138.0, 1.2458, 17.2, 9.7, 1000),
];

/// The heights made, mm.
pub const HEIGHTS: [u32; 5] = [700, 900, 1220, 1500, 1820];
/// The lengths made, mm.
pub const LENGTHS: [u32; 4] = [450, 500, 600, 750];

/// Bottom of a towel radiator above the floor, m.
pub const OFF_FLOOR: f64 = 0.15;

/// Its connection stubs under its bottom, m.
const STUB: f64 = 0.03;

/// One size of a range of towel radiators, as the maker's table gives it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TowelSize {
    /// mm.
    pub height: u32,
    /// mm.
    pub length: u32,
    /// Output at 75/65/20 °C, W.
    pub output_w: f64,
    /// The exponent of its characteristic.
    pub exponent: f64,
    pub mass_kg: f64,
    pub water_l: f64,
    /// The most an electric heating element may give, W; 0 for none.
    #[serde(default)]
    pub electric_w: u32,
}

/// A part fitted to each towel radiator of a range: its order code and
/// name, where `{w}` stands for the electric element's power in W
/// (`{w4}` with four digits).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TowelPart {
    pub code: String,
    pub name: String,
}

/// A range of towel radiators (George 2026-12-06: from the element
/// library, folder `rebrikove-radiatory`): two upright profiles with
/// horizontal tubes, connected from below in the middle.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TowelRange {
    /// Its code in the library (`KORALUX-KLCM`).
    pub id: String,
    pub maker: String,
    /// The range's name (`KORALUX LINEAR CLASSIC-M`).
    pub name: String,
    /// The short mark in drawings and lists (`KLCM`).
    pub mark: String,
    /// The maker's order code, where `{h}` and `{l}` stand for height
    /// and length in mm, `{h10}` and `{l10}` for them in cm with three
    /// digits: `KLC-{h10}{l10}-00M10`.
    pub code_format: String,
    pub sizes: Vec<TowelSize>,
    /// The valve set under it.
    pub valve: TowelPart,
    /// The electric heating element, where the range takes one.
    #[serde(default)]
    pub electric: Option<TowelPart>,
    /// The upright profiles' width and depth, mm.
    pub profile_mm: [f64; 2],
    /// The tubes' diameter, mm.
    pub tube_mm: f64,
    /// The spacing of its two connections, mm.
    pub connection_mm: f64,
    #[serde(default)]
    pub about: String,
    pub source: String,
}

/// KORADO's tables of KORALUX LINEAR CLASSIC-M as the program has them.
const KORALUX_SOURCE: &str =
    "KORADO, technický cenník KORALUX, s. 10 a 22 (korado/koralux-cennik-str10, -str22)";

impl TowelRange {
    /// The size `height` × `length`, if made.
    pub fn size(&self, height: u32, length: u32) -> Option<&TowelSize> {
        self.sizes
            .iter()
            .find(|s| s.height == height && s.length == length)
    }

    /// Whether it is whole and sound, as read from the element library.
    pub fn check_library(&self) -> Result<(), String> {
        let code_ok = !self.id.is_empty()
            && self.id.chars().count() <= 32
            && self
                .id
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_');
        if !code_ok {
            return Err(format!(
                "the code \"{}\" must have 1 to 32 letters, digits, - or _",
                self.id
            ));
        }
        let mut texts = vec![
            ("maker", &self.maker, 200),
            ("name", &self.name, 200),
            ("mark", &self.mark, 20),
            ("codeFormat", &self.code_format, 80),
            ("about", &self.about, 1000),
            ("source", &self.source, 1000),
            ("valve", &self.valve.code, 80),
            ("valve", &self.valve.name, 300),
        ];
        if let Some(e) = &self.electric {
            texts.push(("electric", &e.code, 80));
            texts.push(("electric", &e.name, 300));
        }
        for (what, v, max) in texts {
            if v.chars().count() > max {
                return Err(format!("\"{what}\" is longer than {max} characters"));
            }
        }
        if self.maker.trim().is_empty()
            || self.name.trim().is_empty()
            || self.mark.trim().is_empty()
        {
            return Err("the item has no name".into());
        }
        if self.source.trim().is_empty() {
            return Err(
                "no source of the data: give \"source\" (the maker's catalogue or data sheet)"
                    .into(),
            );
        }
        if self.sizes.is_empty() || self.sizes.len() > 400 {
            return Err("a range must have 1 to 400 sizes".into());
        }
        let within = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        for (i, z) in self.sizes.iter().enumerate() {
            if !(300..=3000).contains(&z.height) || !(200..=2000).contains(&z.length) {
                return Err(format!(
                    "sizes[{i}]: the height must be 300 to 3000 mm, the length 200 to 2000 mm"
                ));
            }
            if self.sizes[..i]
                .iter()
                .any(|x| x.height == z.height && x.length == z.length)
            {
                return Err(format!(
                    "sizes[{i}]: the size {} × {} twice",
                    z.height, z.length
                ));
            }
            if !within(z.output_w, 1.0, 10_000.0)
                || !within(z.exponent, 1.0, 2.0)
                || !within(z.mass_kg, 0.0, 500.0)
                || !within(z.water_l, 0.0, 200.0)
                || z.electric_w > 5000
            {
                return Err(format!(
                    "sizes[{i}]: output 1 to 10000 W, exponent 1 to 2, mass up to 500 kg, water up to 200 l, electric element up to 5000 W"
                ));
            }
        }
        let [pw, pd] = self.profile_mm;
        if !within(pw, 5.0, 200.0)
            || !within(pd, 5.0, 200.0)
            || !within(self.tube_mm, 5.0, 100.0)
            || !within(self.connection_mm, 20.0, 1000.0)
        {
            return Err(
                "the profile must be 5 to 200 mm, the tubes 5 to 100 mm, the connections 20 to 1000 mm apart"
                    .into(),
            );
        }
        Ok(())
    }

    /// Whether this range may stand in place of the built-in `old`: it
    /// still makes every size `old` makes, as a project may have drawn it.
    pub fn keeps(&self, old: &TowelRange) -> Result<(), String> {
        for z in &old.sizes {
            if self.size(z.height, z.length).is_none() {
                return Err(format!(
                    "the size {} × {} of the built-in range is missing: a project may have drawn it",
                    z.height, z.length
                ));
            }
        }
        Ok(())
    }
}

/// The ranges built in: KORADO KORALUX LINEAR CLASSIC-M.
pub fn built_in_ranges() -> &'static [TowelRange] {
    static BUILT_IN: std::sync::OnceLock<Vec<TowelRange>> = std::sync::OnceLock::new();
    BUILT_IN.get_or_init(|| {
        vec![TowelRange {
            id: "KORALUX-KLCM".into(),
            maker: "KORADO".into(),
            name: "KORALUX LINEAR CLASSIC-M".into(),
            mark: "KLCM".into(),
            code_format: "KLC-{h10}{l10}-00M10".into(),
            sizes: SIZES
                .iter()
                .map(|s| TowelSize {
                    height: s.h,
                    length: s.l,
                    output_w: s.qn,
                    exponent: s.n,
                    mass_kg: s.mass,
                    water_l: s.water,
                    electric_w: s.el_max,
                })
                .collect(),
            valve: TowelPart {
                code: "Z-D040".into(),
                name: "KORADO ARMATURA HM, priama, biela, s termostatickou hlavicou".into(),
            },
            electric: Some(TowelPart {
                code: "Z-KT7R-{w4}-10".into(),
                name: "KORADO elektrické vykurovacie teleso EL07 {w} W s regulátorom teploty, biele, 230 V, IP44".into(),
            }),
            profile_mm: [40.0, 30.0],
            tube_mm: 20.0,
            connection_mm: 50.0,
            about: "Vodorovné oceľové rúrky Ø 20 mm medzi dvoma zvislými profilmi 40 × 30 mm, pripojenie zospodu v strede s roztečou 50 mm, G 1/2\" vnútorný, najviac 110 °C a 1,0 MPa.".into(),
            source: KORALUX_SOURCE.into(),
        }]
    })
}

static LIBRARY: std::sync::OnceLock<fn() -> Option<Vec<TowelRange>>> = std::sync::OnceLock::new();

/// Give the ranges of the element library (the program does it as it
/// starts): the built-in ranges with the library's laid over them, none
/// when it changes nothing.
pub fn set_library(f: fn() -> Option<Vec<TowelRange>>) {
    let _ = LIBRARY.set(f);
}

/// Every range: the built-in KORALUX first (or the library's in its
/// place), then the library's own.
pub fn ranges() -> &'static [TowelRange] {
    static ALL: std::sync::OnceLock<&'static [TowelRange]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| match LIBRARY.get().and_then(|f| f()) {
        Some(v) if !v.is_empty() => Box::leak(v.into_boxed_slice()),
        _ => built_in_ranges(),
    })
}

/// A starter object for each range of the library (the built-in one has
/// PilonDesigner's towel radiator): the size nearest 1220 × 500.
pub fn library_starters() -> Vec<CatalogueObject> {
    ranges()
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, r)| {
            let z = r
                .sizes
                .iter()
                .min_by_key(|z| (z.height as i64 - 1220).abs() + (z.length as i64 - 500).abs())?;
            Some(
                TowelRail {
                    height: z.height,
                    length: z.length,
                    range: i as u16,
                }
                .object(),
            )
        })
        .collect()
}

/// `format` with `{h}`, `{l}` (mm), `{h10}`, `{l10}` (cm, three digits),
/// `{w}` and `{w4}` (W, four digits) filled in.
fn fill(format: &str, h: u32, l: u32, w: u32) -> String {
    format
        .replace("{h10}", &format!("{:03}", h / 10))
        .replace("{l10}", &format!("{:03}", l / 10))
        .replace("{h}", &h.to_string())
        .replace("{l}", &l.to_string())
        .replace("{w4}", &format!("{w:04}"))
        .replace("{w}", &w.to_string())
}

/// One towel radiator of a range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TowelRail {
    /// mm.
    pub height: u32,
    /// mm.
    pub length: u32,
    /// Its range: its place in [`ranges`] (0 the built-in KORALUX).
    pub range: u16,
}

impl TowelRail {
    /// Its range (the built-in one where the place is not known).
    pub fn range(&self) -> &'static TowelRange {
        let all = ranges();
        all.get(self.range as usize).unwrap_or(&all[0])
    }

    fn size(&self) -> Option<&'static TowelSize> {
        self.range().size(self.height, self.length)
    }

    /// Every size KORADO makes (the built-in range), smallest output
    /// first.
    pub fn all() -> Vec<TowelRail> {
        Self::all_of(0)
    }

    /// Every size of the range `range`, smallest output first.
    pub fn all_of(range: u16) -> Vec<TowelRail> {
        let Some(r) = ranges().get(range as usize) else {
            return vec![];
        };
        let mut v: Vec<TowelRail> = r
            .sizes
            .iter()
            .map(|s| TowelRail {
                height: s.height,
                length: s.length,
                range,
            })
            .collect();
        v.sort_by(|a, b| a.nominal_w().total_cmp(&b.nominal_w()));
        v
    }

    /// Its output at 75/65/20 °C, W; 0 for a size not made.
    pub fn nominal_w(&self) -> f64 {
        self.size().map_or(0.0, |s| s.output_w)
    }

    /// The exponent of its characteristic.
    pub fn exponent(&self) -> Option<f64> {
        self.size().map(|s| s.exponent)
    }

    /// Its output at the mean temperature difference `dt` K to the room
    /// (STN EN 442-2), W.
    pub fn output_w(&self, dt: f64) -> f64 {
        match self.size() {
            Some(s) if dt > 0.0 => s.output_w * (dt / 50.0).powf(s.exponent),
            _ => 0.0,
        }
    }

    /// Mass kg and water content l.
    pub fn mass_water(&self) -> Option<(f64, f64)> {
        self.size().map(|s| (s.mass_kg, s.water_l))
    }

    /// Power of its electric heating element: the most KORADO allows for
    /// the size, W.
    pub fn electric_w(&self) -> u32 {
        self.size().map_or(0, |s| s.electric_w)
    }

    /// Its type and size, height × width in cm as the office writes
    /// radiators (George 2026-11-29): KLCM 122×60 cm.
    pub fn label(&self) -> String {
        format!(
            "{} {}×{} cm",
            self.range().mark,
            cm(self.height),
            cm(self.length)
        )
    }

    /// The maker's order code: KLC-122060-00M10.
    pub fn code(&self) -> String {
        fill(
            &self.range().code_format,
            self.height,
            self.length,
            self.electric_w(),
        )
    }

    /// What it is fitted with: code and name.
    pub fn fittings(&self) -> Vec<(String, String)> {
        self.fittings_of(self.range())
    }

    fn fittings_of(&self, r: &TowelRange) -> Vec<(String, String)> {
        let w = r.size(self.height, self.length).map_or(0, |s| s.electric_w);
        let (h, l) = (self.height, self.length);
        let mut v = vec![(fill(&r.valve.code, h, l, w), fill(&r.valve.name, h, l, w))];
        if let Some(e) = r.electric.as_ref().filter(|_| w > 0) {
            v.push((fill(&e.code, h, l, w), fill(&e.name, h, l, w)));
        }
        v
    }

    /// Its catalogue key.
    pub fn key(&self) -> String {
        match self.range {
            0 => format!("koralux-klcm-{}-{}", self.height, self.length),
            _ => format!("rebrik-{}-{}-{}", self.range().id, self.height, self.length),
        }
    }

    /// The towel radiator a catalogue key names; the starter's
    /// `pd-kupelnovy-rebrik` is a KLCM 1220.500.
    pub fn of_key(key: &str) -> Option<TowelRail> {
        let key = key.rsplit('/').next().unwrap_or(key);
        if key == "pd-kupelnovy-rebrik" {
            return Some(TowelRail {
                height: 1220,
                length: 500,
                range: 0,
            });
        }
        let (range, rest) = match key.strip_prefix("koralux-klcm-") {
            Some(rest) => (0, rest),
            None => {
                // rebrik-<code>-<h>-<l>, the code may hold "-"
                let rest = key.strip_prefix("rebrik-")?;
                let mut parts = rest.rsplitn(3, '-');
                let l = parts.next()?;
                let h = parts.next()?;
                let code = parts.next()?;
                let i = ranges().iter().position(|r| r.id == code)?;
                let t = TowelRail {
                    height: h.parse().ok()?,
                    length: l.parse().ok()?,
                    range: i as u16,
                };
                return t.size().is_some().then_some(t);
            }
        };
        let mut it = rest.split('-');
        let height = it.next()?.parse().ok()?;
        let length = it.next()?.parse().ok()?;
        let t = TowelRail {
            height,
            length,
            range,
        };
        (it.next().is_none() && t.size().is_some()).then_some(t)
    }

    /// As a catalogue object: its back to the wall on y = 0, 30 mm off
    /// it, its bottom 150 mm off the floor; the water connections in the
    /// middle underneath, 50 mm apart.
    pub fn object(&self) -> CatalogueObject {
        self.object_of(self.range())
    }

    /// [`Self::object`] of the range `r` (the built-in one for the
    /// catalogue's starter: made while the library is being prepared).
    pub fn object_of(&self, r: &TowelRange) -> CatalogueObject {
        let size = r.size(self.height, self.length);
        let electric_w = size.map_or(0, |s| s.electric_w);
        let nominal_w = size.map_or(0.0, |s| s.output_w);
        let exponent = size.map(|s| s.exponent);
        let order_code = fill(&r.code_format, self.height, self.length, electric_w);
        let key = match self.range {
            0 => format!("koralux-klcm-{}-{}", self.height, self.length),
            _ => format!("rebrik-{}-{}-{}", r.id, self.height, self.length),
        };
        let (w, h) = (self.length as f64 / 1000.0, self.height as f64 / 1000.0);
        let gap = 0.03;
        // the upright profiles (KORALUX 40 wide, 30 deep)
        let (pw, pd) = (r.profile_mm[0] / 1000.0, r.profile_mm[1] / 1000.0);
        let yc = -gap - pd / 2.0;
        let z0 = STUB;
        let mut b = Build::new();
        for (name, x) in [
            ("Left profile", -w / 2.0 + pw / 2.0),
            ("Right profile", w / 2.0 - pw / 2.0),
        ] {
            b.add(
                name,
                appliance_white(),
                soft_box(
                    v3(x - pw / 2.0, -gap - pd, z0),
                    v3(x + pw / 2.0, -gap, z0 + h),
                    0.012,
                    0.004,
                ),
                false,
            );
        }
        // tubes (KORALUX Ø 20), evenly spaced about 60 mm apart
        let tube = r.tube_mm / 2000.0;
        let half = r.connection_mm / 2000.0;
        let span = h - 0.08;
        let count = ((span / 0.06).round() as usize).max(2);
        for i in 0..count {
            let z = z0 + 0.04 + span * i as f64 / (count - 1) as f64;
            b.add(
                "Tube",
                appliance_white(),
                cuboid(
                    v3(-w / 2.0 + pw, yc - tube, z - tube),
                    v3(w / 2.0 - pw, yc + tube, z + tube),
                ),
                false,
            );
        }
        let brass = metal("Brass", [196, 160, 92], 0.3);
        b.add(
            "Connection UKP DN15",
            brass.clone(),
            cylinder(v2(-half, yc), 0.008, 0.0, z0),
            false,
        );
        b.add(
            "Connection UKS DN15",
            brass,
            cylinder(v2(half, yc), 0.008, 0.0, z0),
            false,
        );
        for z in [z0 + 0.1_f64.min(h / 3.0), z0 + h - 0.1] {
            for x in [-w / 2.0 + pw / 2.0, w / 2.0 - pw / 2.0] {
                b.add(
                    "Bracket",
                    appliance_white(),
                    cuboid(v3(x - 0.01, -gap, z - 0.01), v3(x + 0.01, 0.0, z + 0.01)),
                    false,
                );
            }
        }
        // in plan: its outline and the line of its tubes
        b.outline(rrect(v2(0.0, -gap - pd / 2.0), w, pd, 0.0, 0));
        b.line(v2(-w / 2.0 + pw, yc), v2(w / 2.0 - pw, yc));
        b.at(OFF_FLOOR - STUB);
        let (mass, water) = size.map_or((0.0, 0.0), |s| (s.mass_kg, s.water_l));
        let description = if self.range == 0 {
            format!(
                "KORADO KORALUX LINEAR CLASSIC-M towel radiator {} × {} cm ({}), {} W at 75/65/20 °C, n = {:.4}, {} kg, {} l; middle bottom connection 50 mm with ARMATURA HM Z-D040; EL07 electric element {} W with regulator (Z-KT7R-{:04}-10)",
                cm(self.height),
                cm(self.length),
                order_code,
                nominal_w.round(),
                exponent.unwrap_or(0.0),
                mass,
                water,
                electric_w,
                electric_w,
            )
        } else {
            let fittings: Vec<String> = self
                .fittings_of(r)
                .iter()
                .map(|(code, name)| format!("{name} ({code})"))
                .collect();
            format!(
                "{} {} towel radiator {} × {} cm ({}), {} W at 75/65/20 °C, n = {:.4}, {} kg, {} l; middle bottom connection {} mm; {}",
                r.maker,
                r.name,
                cm(self.height),
                cm(self.length),
                order_code,
                nominal_w.round(),
                exponent.unwrap_or(0.0),
                mass,
                water,
                r.connection_mm,
                fittings.join("; "),
            )
        };
        let mut c = b.finish(
            &key,
            &format!(
                "{} {} {}×{} cm",
                r.maker,
                r.name,
                cm(self.height),
                cm(self.length)
            ),
            &description,
            ObjectCategory::Hvac,
            ("IfcSpaceHeater", "RADIATOR"),
            Mount::Wall,
        );
        if electric_w > 0 {
            c.object.supply = Some(Supply::single(electric_w as f64, false));
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_towel_radiator_is_korado_s_size() {
        let t = TowelRail {
            height: 1220,
            length: 600,
            range: 0,
        };
        assert_eq!(t.nominal_w(), 596.0);
        assert_eq!(t.electric_w(), 500);
        assert_eq!(t.code(), "KLC-122060-00M10");
        assert_eq!(t.label(), "KLCM 122×60 cm");
        assert_eq!(TowelRail::of_key(&t.key()), Some(t));
        assert_eq!(TowelRail::of_key("koralux-klcm-1220-550"), None);
        assert_eq!(
            TowelRail::of_key("starter/pd-kupelnovy-rebrik").map(|x| x.length),
            Some(500)
        );
        // KORADO's p. 22: 700.450 at 55/45/20 gives 137 W, 1820.750 609 W
        let small = TowelRail {
            height: 700,
            length: 450,
            range: 0,
        };
        assert!((small.output_w(30.0) - 137.0).abs() < 1.5);
        let big = TowelRail {
            height: 1820,
            length: 750,
            range: 0,
        };
        // KORADO's own table runs up to 1.2 % above its exponent here
        assert!((big.output_w(30.0) / 609.0 - 1.0).abs() < 0.015);
        assert_eq!(big.fittings()[1].0, "Z-KT7R-1000-10");
        assert_eq!(TowelRail::all().len(), 20);
        let o = t.object();
        let (lo, hi) = o.object.bounds();
        assert!((hi.x - lo.x - 0.6).abs() < 1e-9);
        assert_eq!(o.object.supply.as_ref().unwrap().power_w, Some(500.0));
        let conns = crate::fixture::part_connectors(&o.object);
        assert_eq!(conns.len(), 2);
        assert!((conns[0].at.x - conns[1].at.x).abs() - 0.05 < 1e-9);
    }
}
