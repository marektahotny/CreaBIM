//! The drains' accessories as products (George 2026-12-09: "prvky
//! všeobecne, odvetracie hlavice, privzdušňovacie hlavice, zátky,
//! čistiaci kus ... samozrejme všetko aj do výkazu"): what a plan writes
//! at a vent head, an air admittance valve or a cleanout, and what the
//! take-off lists, from the maker's data.
//!
//! Sources:
//! - HL810 "Ventilation/air inlet chimney termination kit DN110 with cap
//!   and protective collar" (roof vent pipe fitting DN110), Hutterer &
//!   Lechner: <https://unicor.rs/pdf/hl810_en.pdf>,
//!   <https://onninen.pl/en/product/HL-End-kit-for-ventilation-aeration-fireplaces-DN110-with-a-roof-and-a-protective-collar-HL810,268142>
//! - HL900N air admittance valve DN110 with reduction DN50/75, 37 l/s,
//!   EN 12380 A1, EAN 9003076909001: <https://www.unicor.rs/pdf/hl900n_en.pdf>
//! - Cleanouts and plugs: the pipe type's own catalogue (Wavin SiTech+,
//!   AS+, HDPE in `data/pipe-types.json`).
//!
//! The HL range (George 2026-12-09: "sortiment HL prosím pozri ... aj
//! odvody z kondenzov ... do knižnice by malo ísť všetko"): the products
//! in [`PRODUCTS`], each with its source; the element library's
//! `kanalizacia-prislusenstvo` adds others. Only what the maker or a
//! seller prints is taken: a size the sources give only as the bag's
//! is left out (HL810, HL901, HL903, HL905N.0, HL21: HL's drawings, DXF
//! from George 2026-12-10), and its body in 3D is then
//! the pipe's own.
//! - HL660/2, HL660/2-80, HL660E rainwater debris traps ("Lapač střešních
//!   splavenin"): HL catalogue 34 (CS), p. 252, sent by George
//!   2026-12-10 (`kanalizacia/hl-katalog-lapac-splavenin-hl660.pdf`).

use crate::pipe_types::{self, Fitting, PipeType};
use creabim_core::mep::Pipe;

/// What a drain accessory is: the valve kind it goes on
/// (`creabim_core::mep::VALVE_KINDS`).
pub const KINDS: [&str; 4] = ["hlavica", "privzdus", "kondenzat", "lapac"];

/// A drain accessory of a maker's range: a vent head, an air admittance
/// valve, a condensate trap or funnel, a downpipe's debris trap.
#[derive(Clone, Debug, PartialEq)]
pub struct DrainProduct {
    /// Its code in files ("HL900N", "HL905N-0").
    pub id: &'static str,
    /// The maker's article ("HL900N", "HL905N.0"): what a plan writes and
    /// the take-off's code.
    pub article: &'static str,
    pub maker: &'static str,
    /// Its name, as the take-off lists it.
    pub name: &'static str,
    /// The valve kind it goes on ([`KINDS`]).
    pub kind: &'static str,
    /// The pipes it fits, outside diameter mm (PP-HT's DN110 is 110).
    pub fits: &'static [f64],
    /// Air or water it passes, l/s; 0 where not printed.
    pub flow_ls: f64,
    /// Its water seal, mm; 0 where none or not printed.
    pub seal_mm: f64,
    /// Its outside size, mm: width, depth, height; none where not
    /// printed.
    pub size_mm: Option<(f64, f64, f64)>,
    /// Its installation height, mm (one with an outlet to the side: the
    /// outlet's axis over its foot); 0 where not printed.
    pub height_mm: f64,
    /// Its outline turned round the pipe's axis, from the maker's
    /// drawing: (mm along the pipe from its end, outwards; radius mm);
    /// above its last point, up to [`Self::size_mm`]'s height from its
    /// first, a box that wide and deep (a valve's body on its spigot);
    /// none where no drawing.
    pub profile: &'static [(f64, f64)],
    pub material: &'static str,
    pub standard: &'static str,
    pub weight_kg: f64,
    pub ean: &'static str,
    /// What else it has.
    pub about: &'static str,
    /// Where its data come from.
    pub source: &'static str,
}

impl DrainProduct {
    /// It fits a pipe `d` mm outside.
    pub fn fits(&self, d: f64) -> bool {
        self.fits.iter().any(|x| (x - d).abs() < 0.6)
    }
}

const HL: &str = "HL Hutterer & Lechner";

/// The HL range's vent heads, air admittance valves and condensate
/// drains, the first of a kind the one a pipe takes by itself.
pub const PRODUCTS: &[DrainProduct] = &[
    DrainProduct {
        id: "HL810",
        article: "HL810",
        maker: HL,
        name: "Odvetrávacia hlavica DN110 s krytom a ochrannou manžetou",
        kind: "hlavica",
        fits: &[110.0],
        flow_ls: 0.0,
        seal_mm: 0.0,
        size_mm: Some((246.0, 246.0, 147.0)),
        height_mm: 0.0,
        // HL's drawing: the socket Ø 118 over the pipe's last 60 mm, its
        // skirt, the hat Ø 246 at 16 over the pipe's end, its cone up to
        // Ø 188,3 at 66, the rim Ø 169 to 74, the top at 87 (147 in all)
        profile: &[
            (-60.0, 59.0),
            (0.0, 59.0),
            (16.0, 63.3),
            (16.0, 123.0),
            (66.0, 94.1),
            (68.0, 84.5),
            (74.0, 84.5),
            (87.0, 0.0),
        ],
        material: "PP",
        standard: "",
        weight_kg: 0.27,
        ean: "9003076908103",
        about: "kryt HL810.0 Ø 246 × 147 mm; manžeta HL810.1 Ø 153 × 42 mm, hrdlo DN110",
        source: "HL technický list HL810 (unicor.rs/pdf/hl810_en.pdf); onninen.pl HL810; HL výkres HL810_2_b.dxf (George 2026-12-10, kanalizacia/hl810-vykres.dxf)",
    },
    DrainProduct {
        id: "HL900N",
        article: "HL900N",
        maker: HL,
        name: "Privzdušňovací ventil DN110 s redukciou DN50/75, dvojitá izolácia",
        kind: "privzdus",
        fits: &[110.0, 75.0, 50.0],
        flow_ls: 37.0,
        seal_mm: 0.0,
        size_mm: Some((130.0, 120.0, 130.0)),
        height_mm: 0.0,
        profile: &[],
        material: "",
        standard: "STN EN 12380, A1",
        weight_kg: 0.25,
        ean: "9003076909001",
        about: "redukcia DN50/75 HL0900.1E, sieťka proti hmyzu HL0900.2E; −20 až +60 °C",
        source: "HL technický list HL900N (unicor.rs/pdf/hl900n_en.pdf); onninen.pl HL900N (rozmery 120 × 130 × 130 mm, 0,25 kg)",
    },
    DrainProduct {
        id: "HL900NECO",
        article: "HL900NECO",
        maker: HL,
        name: "Privzdušňovací ventil DN110, dvojitá izolácia",
        kind: "privzdus",
        fits: &[110.0],
        flow_ls: 37.0,
        seal_mm: 0.0,
        size_mm: None,
        height_mm: 130.0,
        profile: &[],
        material: "PP",
        standard: "STN EN 12380-1",
        weight_kg: 0.46,
        ean: "9003076016839",
        about: "odnímateľná sieťka proti hmyzu",
        source: "HL technický list HL900NECO (unicor.rs/pdf/hl900neco_en.pdf)",
    },
    DrainProduct {
        id: "HL901",
        article: "HL901",
        maker: HL,
        name: "Privzdušňovací ventil DN75/90/110, tepelne izolovaný",
        kind: "privzdus",
        fits: &[75.0, 90.0, 110.0],
        flow_ls: 32.0,
        seal_mm: 0.0,
        size_mm: Some((158.0, 119.0, 152.0)),
        height_mm: 0.0,
        // HL's drawing: the spigot DN90 56 long, the body 158 × 119 on it,
        // 152 in all; into DN75 or DN110 through its seal HL01101D
        profile: &[(0.0, 45.0), (56.0, 45.0)],
        material: "ABS/PP",
        standard: "STN EN 12380, A1",
        weight_kg: 0.362,
        ean: "9003076031269",
        about: "nátrubok DN90 dĺžky 56 mm, teleso 158 × 119 mm, výška 152 mm; tesnenie HL01101D na DN75/110; sieťka proti hmyzu HL0901.1E",
        source: "HL technický list HL901 (unicor.rs/pdf/hl901_en.pdf); onninen.pl HL901; HL výkres HL901_2_a.dxf (George 2026-12-10, kanalizacia/hl901-vykres.dxf)",
    },
    DrainProduct {
        id: "HL903",
        article: "HL903",
        maker: HL,
        name: "Privzdušňovací ventil DN32/40/50 s izolačným krytom",
        kind: "privzdus",
        fits: &[32.0, 40.0, 50.0],
        flow_ls: 8.0,
        seal_mm: 0.0,
        size_mm: Some((63.0, 72.0, 114.0)),
        height_mm: 0.0,
        // HL's drawing: the body DN50 with its thread R 6/4" 48 high, the
        // insulating cover 63 × 72 × 66 on it, 114 in all; the adapter
        // HL0904.0E (DN50 57, DN40 30, DN32 45 long) not drawn
        profile: &[(0.0, 25.0), (48.0, 25.0)],
        material: "ABS/PP",
        standard: "STN EN 12380, A1",
        weight_kg: 0.139,
        ean: "9003076029013",
        about: "teleso DN50 so závitom R 6/4\" a krytom 63 × 72 mm, výška 114 mm; prechodka HL0904.0E DN50/40/32 (dĺžka 132 mm), prevlečná matica HL01047D, tesnenie HL01008D; sieťka na rýchle čistenie",
        source: "HL technický list HL903 (unicor.rs/pdf/hl903_en.pdf); onninen.pl HL903; HL výkres HL903_2_a.dxf (George 2026-12-10, kanalizacia/hl903-vykres.dxf)",
    },
    DrainProduct {
        id: "HL904",
        article: "HL904",
        maker: HL,
        name: "Privzdušňovací ventil DN40",
        kind: "privzdus",
        fits: &[40.0],
        flow_ls: 5.25,
        seal_mm: 0.0,
        size_mm: None,
        height_mm: 97.0,
        profile: &[],
        material: "PP",
        standard: "STN EN 12380, A1",
        weight_kg: 0.075,
        ean: "9003076909049",
        about: "s adaptérom DN32/50 HL0904.0E, s T-kusom DN40 × 6/4\" HL904T",
        source: "HL technický list HL904 (unicor.rs/pdf/hl904_en.pdf)",
    },
    DrainProduct {
        id: "HL905N-0",
        article: "HL905N.0",
        maker: HL,
        name: "Privzdušňovací ventil DN50/75 pod omietku, do inštalačnej šachty, bez krycej dosky",
        kind: "privzdus",
        fits: &[50.0, 75.0],
        flow_ls: 13.0,
        seal_mm: 0.0,
        size_mm: Some((165.0, 83.0, 180.0)),
        height_mm: 0.0,
        // HL's drawing: the housing on its spigot DN75 (DN50 inside), 180
        // high, 165 wide with its clips, 83 deep into the wall at least
        // (165 at most), the spigot's axis 38 from its back
        profile: &[(0.0, 37.5)],
        material: "PP/ABS",
        standard: "STN EN 12380, A1; STN EN 12056-2",
        weight_kg: 0.336,
        ean: "9003076036066",
        about: "výška 180 mm, šírka 165 mm, hĺbka v stene min. 83 / max. 165 mm, mriežka 105 × 105 mm; s prístupom ku kanalizácii; krycia doska zvlášť (HL905.4)",
        source: "HL vyhlásenie o parametroch č. 106 (unicor.rs/pdf/HL905N-PDF.pdf); onninen.pl HL905N.0; HL výkres HL905N.0_2_a1.dxf (George 2026-12-10, kanalizacia/hl905n0-vykres.dxf)",
    },
    DrainProduct {
        id: "HL136N",
        article: "HL136N",
        maker: HL,
        name: "Sifón na kondenzát DN32 so zápachovou uzávierkou 60 mm a guľovou spätnou klapkou",
        kind: "kondenzat",
        fits: &[32.0, 40.0],
        flow_ls: 0.0,
        seal_mm: 60.0,
        size_mm: None,
        height_mm: 95.0,
        profile: &[],
        material: "PP",
        standard: "",
        weight_kg: 0.0,
        ean: "9003076018390",
        about: "odtok DN40 × 1 1/4\" alebo DN32, prívod hadica d 12–18 mm; zvislo alebo vodorovne; pre klimatizácie a kotly",
        source: "HL technický list HL136N (unicor.rs/pdf/hl136n_en.pdf)",
    },
    DrainProduct {
        id: "HL138N",
        article: "HL138N",
        maker: HL,
        name: "Podomietkový sifón na kondenzát DN32, 100 × 100 mm",
        kind: "kondenzat",
        fits: &[32.0],
        flow_ls: 120.0 / 3600.0,
        seal_mm: 0.0,
        size_mm: Some((100.0, 60.0, 100.0)),
        height_mm: 0.0,
        profile: &[],
        material: "PP/ABS",
        standard: "",
        weight_kg: 0.266,
        ean: "9003076051892",
        about: "prívod Ø 20–32 mm (vnútorný min. 18 mm), 120 l/h; montážna hĺbka min. 60 mm; krycia doska HL0138.2E",
        source: "HL technický list HL138N (media.hornbach.at as.111537137); HL138 (unicor.rs/pdf/hl138_en.pdf: 100 × 100 mm, hĺbka min. 60 mm)",
    },
    DrainProduct {
        id: "HL21",
        article: "HL21",
        maker: HL,
        name: "Kvapkový lievik DN32 so zápachovou uzávierkou",
        kind: "kondenzat",
        fits: &[32.0],
        flow_ls: 0.17,
        seal_mm: 60.0,
        size_mm: Some((92.0, 55.0, 104.0)),
        height_mm: 81.0,
        // HL's drawing: the outlet DN32 60 long out of the wall pipe, the
        // cup 92 × 55 on it, 104 high, the outlet's axis 81 over its foot
        profile: &[(0.0, 16.0), (60.0, 16.0)],
        material: "PP",
        standard: "DIN 19541, STN EN 1451",
        weight_kg: 0.09,
        ean: "9003076500215",
        about: "kalich 92 × 55 mm, výška 104 mm, os odtoku 81 mm nad dnom, odtok DN32 dĺžky 60 mm; kondenzát z klimatizácií a tepelných čerpadiel, poistné ventily ohrievačov; voľný výtok",
        source: "HL technický list HL21 (media.hornbach.at as.157620693); inrusstrade.ru HL21; HL výkres HL21_2_a.dxf (George 2026-12-10, kanalizacia/hl21-vykres.dxf)",
    },
    DrainProduct {
        id: "HL660-2",
        article: "HL660/2",
        maker: HL,
        name: "Lapač strešných splavenín DN110/125 s vylamovacím krúžkom",
        kind: "lapac",
        fits: &[110.0, 125.0],
        flow_ls: 6.6,
        seal_mm: 0.0,
        size_mm: Some((327.0, 164.0, 276.0)),
        height_mm: 0.0,
        profile: &[],
        material: "PP stabilizovaný proti UV",
        standard: "STN EN 1451-1, STN EN 12056",
        weight_kg: 0.8,
        ean: "9003076011902",
        about: "nemrznúca a suchá zápachová klapka; zvislý odtok; vylamovací tesniaci krúžok pre dažďový zvod Ø 75, 90, 100 a 110 mm, kôš na splaveniny, čistiace veko",
        source: "HL katalóg 34 (CS), s. 252: HL660/2, HL660/2-80, HL660E",
    },
    DrainProduct {
        id: "HL660-2-80",
        article: "HL660/2-80",
        maker: HL,
        name: "Lapač strešných splavenín DN110/125 pre zvod Ø 80–110 mm",
        kind: "lapac",
        fits: &[110.0, 125.0],
        flow_ls: 6.6,
        seal_mm: 0.0,
        size_mm: Some((327.0, 164.0, 276.0)),
        height_mm: 0.0,
        profile: &[],
        material: "PP stabilizovaný proti UV",
        standard: "STN EN 1451-1, STN EN 12056",
        weight_kg: 0.8,
        ean: "9003076012626",
        about: "nemrznúca a suchá zápachová klapka; zvislý odtok; krúžok pre dažďový zvod Ø 80, 100, 110 mm, kôš na splaveniny, čistiace veko",
        source: "HL katalóg 34 (CS), s. 252: HL660/2, HL660/2-80, HL660E",
    },
    DrainProduct {
        id: "HL660E",
        article: "HL660E",
        maker: HL,
        name: "Lapač strešných splavenín DN110/125 s vyrezávacím krúžkom",
        kind: "lapac",
        fits: &[110.0, 125.0],
        flow_ls: 6.6,
        seal_mm: 0.0,
        size_mm: Some((327.0, 164.0, 276.0)),
        height_mm: 0.0,
        profile: &[],
        material: "PP stabilizovaný proti UV",
        standard: "STN EN 1451-1, STN EN 12056",
        weight_kg: 0.8,
        ean: "9003076029556",
        about: "nemrznúca a suchá zápachová klapka; zvislý odtok; vyrezávací tesniaci krúžok pre dažďový zvod Ø 50–120 mm, kôš na splaveniny, čistiace veko; krúžok HL0600.5E pre hranaté zvody 80–100 mm zvlášť",
        source: "HL katalóg 34 (CS), s. 252: HL660/2, HL660/2-80, HL660E",
    },
];

/// Every drain accessory product: the built-in ones ([`PRODUCTS`]) and
/// after them those of the element library (`kanalizacia-prislusenstvo`),
/// read once.
pub fn all() -> &'static [DrainProduct] {
    static ALL: std::sync::OnceLock<&'static [DrainProduct]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| crate::extlib::devices(crate::extlib::DRAIN_PARTS, PRODUCTS))
}

pub fn by_id(id: &str) -> Option<&'static DrainProduct> {
    all().iter().find(|p| p.id == id)
}

/// The products for a valve of `kind` on a pipe `d` mm outside.
pub fn for_valve(kind: &str, d: f64) -> impl Iterator<Item = &'static DrainProduct> + '_ {
    all().iter().filter(move |p| p.kind == kind && p.fits(d))
}

/// The product a valve of `kind` on a pipe `d` mm outside has: the one
/// chosen where it fits, else the first that fits.
pub fn chosen(kind: &str, d: f64, product: Option<&str>) -> Option<&'static DrainProduct> {
    product
        .and_then(by_id)
        .filter(|p| p.kind == kind)
        .or_else(|| for_valve(kind, d).next())
}

/// A drain accessory as the element library holds it
/// (`kanalizacia-prislusenstvo/<id>.json`).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrainProductFile {
    pub id: String,
    /// The maker's article; the id where not given.
    #[serde(default)]
    pub article: String,
    pub maker: String,
    pub name: String,
    pub kind: String,
    pub fits: Vec<f64>,
    #[serde(default)]
    pub flow_ls: f64,
    #[serde(default)]
    pub seal_mm: f64,
    #[serde(default)]
    pub size_mm: Option<(f64, f64, f64)>,
    #[serde(default)]
    pub height_mm: f64,
    /// [mm along the pipe from its end, radius mm], from the maker's drawing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profile: Vec<(f64, f64)>,
    #[serde(default)]
    pub material: String,
    #[serde(default)]
    pub standard: String,
    #[serde(default)]
    pub weight_kg: f64,
    #[serde(default)]
    pub ean: String,
    #[serde(default)]
    pub about: String,
    pub source: String,
}

impl crate::extlib::Device for DrainProduct {
    type File = DrainProductFile;

    fn code(&self) -> &str {
        self.id
    }

    fn from_file(f: DrainProductFile) -> Result<Self, String> {
        use crate::extlib::{check_number as num, check_text as text, keep};
        crate::extlib::check_code(&f.id)?;
        text("maker", &f.maker, true, 200)?;
        text("article", &f.article, false, 100)?;
        text("name", &f.name, true, 300)?;
        if !KINDS.contains(&f.kind.as_str()) {
            return Err(format!("kind must be one of {}", KINDS.join(", ")));
        }
        text("material", &f.material, false, 100)?;
        text("standard", &f.standard, false, 200)?;
        text("ean", &f.ean, false, 20)?;
        text("about", &f.about, false, 1000)?;
        crate::extlib::check_source(&f.source)?;
        if f.fits.is_empty() || f.fits.len() > 20 {
            return Err("fits: 1 to 20 pipe sizes".into());
        }
        for d in &f.fits {
            num("fits", *d, 10.0, 2000.0)?;
        }
        num("flowLs", f.flow_ls, 0.0, 1000.0)?;
        num("sealMm", f.seal_mm, 0.0, 500.0)?;
        num("heightMm", f.height_mm, 0.0, 5000.0)?;
        num("weightKg", f.weight_kg, 0.0, 1000.0)?;
        if let Some((w, d, h)) = f.size_mm {
            num("sizeMm", w, 1.0, 5000.0)?;
            num("sizeMm", d, 1.0, 5000.0)?;
            num("sizeMm", h, 1.0, 5000.0)?;
        }
        if f.profile.len() > 200 {
            return Err("profile: at most 200 points".into());
        }
        for (z, r) in &f.profile {
            num("profile", *z, -2000.0, 2000.0)?;
            num("profile", *r, 0.0, 2000.0)?;
        }
        let article = if f.article.trim().is_empty() {
            f.id.clone()
        } else {
            f.article
        };
        Ok(DrainProduct {
            id: keep(f.id),
            article: keep(article),
            maker: keep(f.maker),
            name: keep(f.name),
            kind: KINDS
                .iter()
                .copied()
                .find(|k| *k == f.kind)
                .unwrap_or("privzdus"),
            fits: Box::leak(f.fits.into_boxed_slice()),
            flow_ls: f.flow_ls,
            seal_mm: f.seal_mm,
            size_mm: f.size_mm,
            height_mm: f.height_mm,
            profile: Box::leak(f.profile.into_boxed_slice()),
            material: keep(f.material),
            standard: keep(f.standard),
            weight_kg: f.weight_kg,
            ean: keep(f.ean),
            about: keep(f.about),
            source: keep(f.source),
        })
    }

    fn to_file(&self) -> DrainProductFile {
        DrainProductFile {
            id: self.id.into(),
            article: self.article.into(),
            maker: self.maker.into(),
            name: self.name.into(),
            kind: self.kind.into(),
            fits: self.fits.to_vec(),
            flow_ls: self.flow_ls,
            seal_mm: self.seal_mm,
            size_mm: self.size_mm,
            height_mm: self.height_mm,
            profile: self.profile.to_vec(),
            material: self.material.into(),
            standard: self.standard.into(),
            weight_kg: self.weight_kg,
            ean: self.ean.into(),
            about: self.about.into(),
            source: self.source.into(),
        }
    }

    /// One in place of a built-in product keeps its kind and every pipe
    /// it fitted: a drawn project's valves rely on them.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.kind != old.kind {
            return Err("the kind differs from the built-in product".into());
        }
        if old.fits.iter().any(|d| !self.fits(*d)) {
            return Err("it no longer fits every pipe the built-in product fits".into());
        }
        Ok(())
    }

    fn same(&self, old: &Self) -> bool {
        DrainProduct {
            source: old.source,
            ..self.clone()
        } == *old
    }
}

/// A drain accessory as a product.
#[derive(Clone, Debug, PartialEq)]
pub struct Product {
    /// What a plan writes beside it, as the office's drawings do:
    /// "HL810-DN100" (George's sample: "HL600-DN100").
    pub mark: String,
    /// What the take-off calls it.
    pub label: String,
    /// The maker's code, or none where the catalogue has none.
    pub code: String,
}

/// The pipe's DN, as its type's size names it; else its nominal size.
fn dn(p: &Pipe) -> f64 {
    pipe_types::by_id(&p.pipe_type)
        .and_then(|t| t.size(p.nominal_mm))
        .and_then(|s| s.dn)
        .unwrap_or(p.nominal_mm)
}

/// The pipe type's catalogue item of `kind` for the pipe's size, whose
/// name holds `name` where given.
fn item<'a>(t: &'a PipeType, kind: &str, d: f64, name: Option<&str>) -> Option<&'a Fitting> {
    t.fittings.iter().find(|f| {
        f.kind == kind && (f.d1 - d).abs() < 0.6 && name.is_none_or(|n| f.name.contains(n))
    })
}

/// The product of a drain valve kind ("hlavica", "privzdus", "kondenzat",
/// "cistiaci") on the pipe `p`, the one chosen (`product`) where it fits,
/// else the range's first that fits; none for the other kinds.
pub fn of_valve(kind: &str, p: &Pipe, product: Option<&str>) -> Option<Product> {
    let d = p.outer_mm;
    let n = dn(p);
    let t = pipe_types::by_id(&p.pipe_type);
    if KINDS.contains(&kind) {
        if let Some(x) = chosen(kind, d, product) {
            // as printed: 120 l/h, 0,17 l/s, 5,25 l/s, 37 l/s
            let num = |v: f64| {
                let t = format!("{v:.2}");
                let t = t.trim_end_matches('0').trim_end_matches('.');
                t.replace('.', ",")
            };
            let flow = if x.flow_ls <= 0.0 {
                String::new()
            } else if x.flow_ls < 0.1 {
                format!(", {} l/h", num(x.flow_ls * 3600.0))
            } else {
                format!(", {} l/s", num(x.flow_ls))
            };
            let std = if x.standard.is_empty() {
                String::new()
            } else {
                format!(", {}", x.standard)
            };
            // a product not of the pipe's size (a drip funnel HL21 DN32
            // over a D50): its own DN as its maker writes it
            let n = if x.fits.iter().any(|f| (f - d).abs() < 0.6) {
                n
            } else {
                x.fits
                    .iter()
                    .copied()
                    .filter(|f| *f <= d + 0.6)
                    .fold(0.0, f64::max)
                    .max(x.fits.first().copied().unwrap_or(n).min(n))
            };
            return Some(Product {
                mark: format!("{}-DN{n:.0}", x.article),
                label: format!("{} {}{flow}{std}", x.maker, x.name),
                code: x.article.into(),
            });
        }
    }
    Some(match kind {
        "hlavica" => Product {
            mark: format!("OH-DN{n:.0}"),
            label: format!("Odvetrávacia hlavica D{d:.0}"),
            code: String::new(),
        },
        "privzdus" => Product {
            mark: format!("PV-DN{n:.0}"),
            label: format!("Privzdušňovací ventil D{d:.0}"),
            code: String::new(),
        },
        "kondenzat" => Product {
            mark: format!("SK-DN{n:.0}"),
            label: format!("Sifón na kondenzát D{d:.0}"),
            code: String::new(),
        },
        "lapac" => Product {
            mark: format!("LS-DN{n:.0}"),
            label: format!("Lapač strešných splavenín D{d:.0}"),
            code: String::new(),
        },
        "cistiaci" => match t.and_then(|t| item(t, "Cleanout", d, None)) {
            Some(f) => Product {
                mark: format!("ČK-DN{n:.0}"),
                label: format!("{} d{d:.0}", f.name),
                code: f.code.clone(),
            },
            None => Product {
                mark: format!("ČK-DN{n:.0}"),
                label: format!(
                    "Čistiaci kus {} D{d:.0}",
                    t.map_or("", |t| t.material.as_str())
                ),
                code: String::new(),
            },
        },
        _ => return None,
    })
}

/// The plug closing a drain pipe's free end, from its type's catalogue
/// ("Zátka", "Zátka hrdlová").
pub fn plug(p: &Pipe) -> Product {
    let d = p.outer_mm;
    let n = dn(p);
    let t = pipe_types::by_id(&p.pipe_type);
    match t.and_then(|t| item(t, "Accessory", d, Some("Zátka"))) {
        Some(f) => Product {
            mark: format!("Z-DN{n:.0}"),
            label: format!("{} d{d:.0}", f.name),
            code: f.code.clone(),
        },
        None => Product {
            mark: format!("Z-DN{n:.0}"),
            label: format!("Zátka {} D{d:.0}", t.map_or("", |t| t.material.as_str())),
            code: String::new(),
        },
    }
}

/// An air admittance valve of a foul drainage, checked where it sits
/// (George 2026-12-09: "privzdušňovací ventil by mal byť asi v rámci
/// predsteny WC, pozor na tieto veci a umiestnenia").
///
/// Sources:
/// - Ing. M. Hartl (Geberit), Přivzdušňovací ventily, as HL gives it
///   (<https://www.koupelny-cz.cz/UserFiles/zbozi/dokumenty/umisteni.pdf>):
///   upright, kept from frost; its air inlets never covered; reachable
///   for upkeep and checks (a removable grille in a pre-wall); only
///   type A below the flood level of the fixtures it serves.
/// - Sokol, Peráčková, Period. Polytech. Mech. Eng. 67(2) 2023, ch. 3.2
///   (`kanalizacia/sokol-perackova-2023-ppme.pdf`): on the stack's top;
///   up to 4 storeys on the stack, 4 to 12 also on every branch pipe,
///   over 12 also a positive air pressure attenuator.
/// - Doc. K. Ondroušek, ČSN EN 12056-2 (75 6760) Vnitřní kanalizace,
///   VVI 4/2002 pp. 147–149 (George 2026-12-09,
///   `kanalizacia/ondrousek-vvi-2002-04-csn-en-12056-2.pdf`): a valve
///   ventilating a stack sized for Qa greater than 8 × Qtot; on a branch
///   pipe by the standard's table 10, in system I 1 × Qtot;
///   Qtot = Qww + Qc + Qp.
#[derive(Clone, Debug, PartialEq)]
pub struct AdmittanceCheck {
    pub valve: creabim_core::ElementId,
    /// The product it is ("HL900N"), where one fits.
    pub product: Option<&'static DrainProduct>,
    /// Upright on its pipe's top end, nothing joined above it.
    pub on_top: bool,
    /// The storeys its stack spans (its levels from its foot to its top).
    pub storeys: usize,
    /// It ventilates a stack (upright pipes 1,5 m high at least, or
    /// taking in a branch pipe), else a branch pipe.
    pub on_stack: bool,
    /// Qtot of what it ventilates: the stack's foot, or the branch pipe
    /// it rises from, l/s (no continuous or pumped flows drawn: Qww).
    pub stack_ls: f64,
    /// The least air flow it must let in (EN 12056-2: a stack's more
    /// than 8 × Qtot, a branch's in system I 1 × Qtot), l/s.
    pub needed_ls: f64,
    /// Its stack's place in plan, m.
    pub stack: glam::DVec2,
}

impl AdmittanceCheck {
    /// Its product lets in enough air: more than a stack needs, at least
    /// what a branch does; none known, no.
    pub fn enough(&self) -> bool {
        self.product.is_some_and(|p| {
            if self.on_stack {
                p.flow_ls > self.needed_ls
            } else {
                p.flow_ls >= self.needed_ls
            }
        })
    }

    /// What its stack needs besides it, by its storeys (Sokol,
    /// Peráčková 2023): 0 nothing, 1 a valve on every branch pipe too,
    /// 2 also a positive air pressure attenuator.
    pub fn more_needed(&self) -> u8 {
        match self.storeys {
            0..=4 => 0,
            5..=12 => 1,
            _ => 2,
        }
    }
}

/// The air admittance valves on the pipes of a foul drainage's
/// calculation, checked.
pub fn admittance_checks(
    model: &creabim_core::Model,
    r: &crate::sanitary::DrainResult,
) -> Vec<AdmittanceCheck> {
    use creabim_core::ElementKind;
    use glam::{DVec2, DVec3};
    let mine = |id| r.pipes.iter().any(|p| p.id == id);
    // the drain's pipes in the model's own heights
    let pipes: Vec<(creabim_core::ElementId, DVec3, DVec3)> = model
        .iter()
        .filter(|e| mine(e.id))
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) => {
                let z = DVec3::Z * model.level(p.level).map_or(0.0, |l| l.elevation);
                Some((e.id, p.start + z, p.end + z))
            }
            _ => None,
        })
        .collect();
    let upright =
        |a: DVec3, b: DVec3| (b - a).truncate().length() < 0.05 && (b.z - a.z).abs() > 0.05;
    let levels: Vec<f64> = model.levels().map(|(_, l)| l.elevation).collect();
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Valve(v) = &e.kind else {
            continue;
        };
        if v.kind != "privzdus" || !mine(v.pipe) {
            continue;
        }
        let Some(&(_, a, b)) = pipes.iter().find(|x| x.0 == v.pipe) else {
            continue;
        };
        let Some(ElementKind::Pipe(pp)) = model.get(v.pipe).map(|h| &h.kind) else {
            continue;
        };
        let at = a.lerp(b, v.t);
        let top = if a.z > b.z { a } else { b };
        let joined = |q: DVec3| {
            pipes
                .iter()
                .filter(|x| x.0 != v.pipe)
                .any(|x| x.1.distance(q) < 0.03 || x.2.distance(q) < 0.03)
        };
        let on_top = upright(a, b) && at.distance(top) < 0.05 && !joined(top);
        // its stack: the upright pipes under it in its plan place
        let xy: DVec2 = at.truncate();
        let stack: Vec<&(creabim_core::ElementId, DVec3, DVec3)> = pipes
            .iter()
            .filter(|x| upright(x.1, x.2) && x.1.truncate().distance(xy) < 0.05)
            .collect();
        let foot = stack.iter().map(|x| x.1.z.min(x.2.z)).fold(at.z, f64::min);
        let storeys = levels
            .iter()
            .filter(|z| **z >= foot - 1e-6 && **z <= at.z)
            .count()
            .max(1);
        let high = stack.iter().map(|x| x.1.z.max(x.2.z)).fold(at.z, f64::max);
        let ids: Vec<creabim_core::ElementId> = stack.iter().map(|x| x.0).collect();
        let on_stack = high - foot >= 1.5 || collects(&pipes, &ids, xy, foot, high);
        // what it carries at its foot: its own pipes and those joined
        // there (the branch a valve's riser stands on)
        let lowest = stack
            .iter()
            .flat_map(|x| [x.1, x.2])
            .min_by(|p, q| p.z.total_cmp(&q.z))
            .unwrap_or(at);
        let stack_ls = r
            .pipes
            .iter()
            .filter(|p| {
                stack.iter().any(|x| x.0 == p.id)
                    || pipes.iter().any(|x| {
                        x.0 == p.id && (x.1.distance(lowest) < 0.03 || x.2.distance(lowest) < 0.03)
                    })
            })
            .map(|p| p.flow_ls)
            .fold(0.0, f64::max);
        out.push(AdmittanceCheck {
            valve: e.id,
            product: chosen("privzdus", pp.outer_mm, v.product.as_deref()),
            on_top,
            storeys,
            on_stack,
            stack_ls,
            needed_ls: if on_stack { 8.0 } else { 1.0 } * stack_ls,
            stack: xy,
        });
    }
    out
}

/// How many stacks of the checked valves have one: a building may have
/// only one stack with an air admittance valve (Peráčková, Dimenzovanie
/// splaškových odpadových potrubí, TZB-info 2018, after STN 73 6760:
/// "V budove môže byť inštalované len jedno odpadové potrubie s
/// privzdušňovacím ventilom"; and only where the stack cannot be taken
/// out over the roof).
pub fn admittance_stacks(checks: &[AdmittanceCheck]) -> usize {
    let mut seen: Vec<glam::DVec2> = vec![];
    for c in checks {
        if !seen.iter().any(|q| q.distance(c.stack) < 0.05) {
            seen.push(c.stack);
        }
    }
    seen.len()
}

/// Does the stack at `xy` (its pipes `stack`, from `lo` up to `top`, m)
/// take in other pipes between its foot and its top: a branch pipe joined
/// to it, so it collects, however short (George 2026-12-10: a stack in
/// the ground ending in the ground floor's WC wall).
fn collects(
    pipes: &[(creabim_core::ElementId, glam::DVec3, glam::DVec3)],
    stack: &[creabim_core::ElementId],
    xy: glam::DVec2,
    lo: f64,
    top: f64,
) -> bool {
    pipes.iter().filter(|x| !stack.contains(&x.0)).any(|x| {
        [x.1, x.2]
            .iter()
            .any(|q| q.truncate().distance(xy) < 0.03 && q.z > lo + 0.01 && q.z < top - 0.01)
    })
}

/// A stack of a foul drainage whose free top has neither a vent head nor
/// an air admittance valve ("Odpadové potrubia bez vetracích potrubí
/// alebo privzdušňovacích ventilov sa nesmú inštalovať", Peráčková,
/// TZB-info 2018 after STN 73 6760), and what it should get there.
#[derive(Clone, Debug, PartialEq)]
pub struct UnventedStack {
    /// Its top pipe, and that pipe's `t` at the top.
    pub pipe: creabim_core::ElementId,
    pub t: f64,
    /// Its top, m in the model.
    pub top: glam::DVec3,
    /// Its top pipe's outside diameter, mm.
    pub outer_mm: f64,
    /// It goes up through the roof (see
    /// [`creabim_core::roofmetal::over_roof`]): a vent
    /// head there; else it ends inside, under the roof: an air admittance
    /// valve on its top, where it cannot be taken out over the roof.
    pub through_roof: bool,
    /// Qtot at its foot, l/s, and the air an admittance valve on it must
    /// let in: more than 8 × Qtot (STN EN 12056-2, after Ondroušek, VVI
    /// 4/2002).
    pub stack_ls: f64,
    pub needed_ls: f64,
    /// What goes on its top: "hlavica" or "privzdus", and the maker's
    /// product that fits and lets in enough air, where there is one.
    pub kind: &'static str,
    pub product: Option<&'static DrainProduct>,
}

/// The stacks of a foul drainage's calculation whose free top has neither
/// a vent head nor an air admittance valve (see [`UnventedStack`]). A
/// stack is upright pipes one over another, 1,5 m high at least or taking
/// in a branch pipe; a fixture's drop is none.
pub fn unvented_stacks(
    model: &creabim_core::Model,
    r: &crate::sanitary::DrainResult,
) -> Vec<UnventedStack> {
    use creabim_core::ElementKind;
    use glam::DVec3;
    let mine = |id| r.pipes.iter().any(|p| p.id == id);
    let pipes: Vec<(creabim_core::ElementId, DVec3, DVec3)> = model
        .iter()
        .filter(|e| mine(e.id))
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) => {
                let z = DVec3::Z * model.level(p.level).map_or(0.0, |l| l.elevation);
                Some((e.id, p.start + z, p.end + z))
            }
            _ => None,
        })
        .collect();
    let upright =
        |a: DVec3, b: DVec3| (b - a).truncate().length() < 0.05 && (b.z - a.z).abs() > 0.05;
    // where fixtures drain and where vents sit
    let mut fixtures: Vec<DVec3> = vec![];
    let mut vents: Vec<DVec3> = vec![];
    for e in model.iter() {
        match &e.kind {
            ElementKind::Object(o) => {
                let floor = model.level(o.level).map_or(0.0, |l| l.elevation);
                for c in creabim_core::fixture::connectors(model, e) {
                    fixtures.push(c.at + DVec3::Z * floor);
                }
            }
            ElementKind::Valve(v) if v.kind == "hlavica" || v.kind == "privzdus" => {
                if let Some(&(_, a, b)) = pipes.iter().find(|x| x.0 == v.pipe) {
                    vents.push(a.lerp(b, v.t));
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    let mut done: Vec<glam::DVec2> = vec![];
    for &(_, a0, _) in pipes.iter().filter(|x| upright(x.1, x.2)) {
        let xy = a0.truncate();
        if done.iter().any(|q| q.distance(xy) < 0.05) {
            continue;
        }
        done.push(xy);
        let stack: Vec<&(creabim_core::ElementId, DVec3, DVec3)> = pipes
            .iter()
            .filter(|x| upright(x.1, x.2) && x.1.truncate().distance(xy) < 0.05)
            .collect();
        let ids: Vec<creabim_core::ElementId> = stack.iter().map(|x| x.0).collect();
        let lo = stack
            .iter()
            .map(|x| x.1.z.min(x.2.z))
            .fold(f64::MAX, f64::min);
        let Some(&&(id, a, b)) = stack
            .iter()
            .max_by(|x, y| x.1.z.max(x.2.z).total_cmp(&y.1.z.max(y.2.z)))
        else {
            continue;
        };
        let top = if a.z > b.z { a } else { b };
        if top.z - lo < 1.5 && !collects(&pipes, &ids, xy, lo, top.z) {
            continue;
        }
        let joined = pipes
            .iter()
            .filter(|x| x.0 != id)
            .any(|x| x.1.distance(top) < 0.03 || x.2.distance(top) < 0.03);
        let fixture = fixtures
            .iter()
            .any(|c| c.truncate().distance(top.truncate()) < 0.1 && (c.z - top.z).abs() < 1.5);
        let vented = vents.iter().any(|v| v.distance(top) < 0.3);
        if joined || fixture || vented {
            continue;
        }
        let Some(ElementKind::Pipe(pp)) = model.get(id).map(|e| &e.kind) else {
            continue;
        };
        let through_roof = creabim_core::roofmetal::over_roof(model, top);
        let stack_ls = r
            .pipes
            .iter()
            .filter(|p| ids.contains(&p.id))
            .map(|p| p.flow_ls)
            .fold(0.0, f64::max);
        let needed_ls = 8.0 * stack_ls;
        let (kind, product) = if through_roof {
            ("hlavica", chosen("hlavica", pp.outer_mm, None))
        } else {
            (
                "privzdus",
                for_valve("privzdus", pp.outer_mm).find(|p| p.flow_ls > needed_ls),
            )
        };
        out.push(UnventedStack {
            pipe: id,
            t: if a.z > b.z { 0.0 } else { 1.0 },
            top,
            outer_mm: pp.outer_mm,
            through_roof,
            stack_ls,
            needed_ls,
            kind,
            product,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hl_range_is_the_makers_with_its_sources() {
        for p in PRODUCTS {
            assert!(KINDS.contains(&p.kind), "{}", p.id);
            assert!(!p.source.is_empty() && !p.fits.is_empty(), "{}", p.id);
            assert_eq!(p.ean.len(), 13, "{}", p.id);
            let file = <DrainProduct as crate::extlib::Device>::to_file(p);
            let back = <DrainProduct as crate::extlib::Device>::from_file(file).unwrap();
            assert_eq!(&back, p);
        }
        // a pipe takes the range's first product that fits it
        assert_eq!(chosen("privzdus", 110.0, None).unwrap().id, "HL900N");
        assert_eq!(chosen("privzdus", 40.0, None).unwrap().id, "HL903");
        assert_eq!(chosen("kondenzat", 32.0, None).unwrap().id, "HL136N");
        // a downpipe's debris trap on its DN110 or KG125 outlet
        assert_eq!(chosen("lapac", 125.0, None).unwrap().id, "HL660-2");
        assert_eq!(chosen("lapac", 110.0, Some("HL660E")).unwrap().id, "HL660E");
        assert!(chosen("lapac", 75.0, None).is_none());
        // the one chosen where it fits; a product of another kind is not
        assert_eq!(chosen("kondenzat", 32.0, Some("HL21")).unwrap().id, "HL21");
        assert_eq!(
            chosen("privzdus", 110.0, Some("HL21")).unwrap().id,
            "HL900N"
        );
        // a library item replacing a built-in one keeps every pipe it fits
        let mut f = <DrainProduct as crate::extlib::Device>::to_file(&PRODUCTS[1]);
        f.fits = vec![110.0];
        let fewer = <DrainProduct as crate::extlib::Device>::from_file(f).unwrap();
        assert!(crate::extlib::Device::keeps(&fewer, &PRODUCTS[1]).is_err());
    }

    #[test]
    fn a_valve_is_written_and_listed_as_its_product() {
        let t = pipe_types::by_id("WSI").unwrap();
        let s = t.size(100.0).unwrap();
        let p = Pipe {
            level: creabim_core::ElementId::new(),
            system: "K".into(),
            start: glam::DVec3::ZERO,
            end: glam::DVec3::Z,
            pipe_type: "WSI".into(),
            nominal_mm: 100.0,
            outer_mm: s.outer_mm,
            inner_mm: s.inner_mm,
            height_mm: None,
            insulation_mm: 0.0,
            insulation_set: false,
            mark: None,
            marks: Vec::new(),
            turn45: None,
            fits: vec![],
        };
        let a = of_valve("privzdus", &p, None).unwrap();
        assert_eq!(
            (a.mark.as_str(), a.code.as_str()),
            ("HL900N-DN100", "HL900N")
        );
        assert!(a.label.contains("37 l/s"), "{}", a.label);
        let a = of_valve("privzdus", &p, Some("HL900NECO")).unwrap();
        assert_eq!(a.code, "HL900NECO");
        assert_eq!(of_valve("hlavica", &p, None).unwrap().mark, "HL810-DN100");
        assert!(of_valve("uzaver", &p, None).is_none());
    }

    /// A WC on the sample house's ground floor draining into a stack
    /// from under the floor up to `top`, with an air admittance valve
    /// at `t` along the stack's upper pipe.
    fn stack_with_valve(top: f64, t: f64) -> (Vec<AdmittanceCheck>, Vec<UnventedStack>) {
        stack_from(-1.0, top, Some(t))
    }

    /// As [`stack_with_valve`], the stack's foot at `foot`, the valve
    /// where there is one.
    fn stack_from(
        foot: f64,
        top: f64,
        t: Option<f64>,
    ) -> (Vec<AdmittanceCheck>, Vec<UnventedStack>) {
        use creabim_core::{Document, Element, ElementKind, Transaction};
        use glam::{DVec2, DVec3};
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let o = creabim_core::catalogue::starter("starter/wc").unwrap();
        let (tx, id) =
            creabim_core::objects::place(doc.model(), &o, level, DVec2::new(3.0, 3.0), 0.0);
        doc.commit(tx).unwrap();
        let e = doc.model().get(id).unwrap();
        let w = creabim_core::fixture::connectors(doc.model(), e)
            .into_iter()
            .find(|c| c.kind == creabim_core::fixture::ConnKind::K)
            .unwrap()
            .at;
        let pipe = |a: DVec3, b: DVec3| {
            Element::new(
                "",
                ElementKind::Pipe(Pipe {
                    level,
                    system: "K".into(),
                    start: a,
                    end: b,
                    pipe_type: "PPHT".into(),
                    nominal_mm: 100.0,
                    outer_mm: 110.0,
                    inner_mm: 104.6,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: false,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                }),
            )
        };
        let s = DVec3::new(w.x, w.y + 0.15, 0.0);
        let at = |z: f64| DVec3::new(s.x, s.y, z);
        let upper = pipe(at(0.02), at(top));
        let valve = t.map(|t| {
            Element::new(
                "",
                ElementKind::Valve(creabim_core::mep::Valve::new(upper.id, t, "privzdus")),
            )
        });
        let mut tx = Transaction::new("drains")
            .insert(pipe(at(foot), at(0.02)))
            .insert(upper)
            .insert(pipe(w, at(0.02)))
            .insert(pipe(at(foot), DVec3::new(s.x, s.y + 4.0, foot - 0.08)));
        if let Some(v) = valve {
            tx = tx.insert(v);
        }
        doc.commit(tx).unwrap();
        let ds = crate::sanitary::DrainSettings::default();
        let r = crate::sanitary::run(doc.model(), "K", &crate::Settings::default(), &ds).unwrap();
        (
            admittance_checks(doc.model(), &r),
            unvented_stacks(doc.model(), &r),
        )
    }

    #[test]
    fn an_air_admittance_valve_belongs_upright_on_its_stacks_top() {
        let (c, open) = stack_with_valve(1.1, 1.0);
        assert!(open.is_empty(), "{open:?}");
        assert_eq!(c.len(), 1, "{c:?}");
        let c = &c[0];
        assert!(c.on_top, "{c:?}");
        assert_eq!(c.product.map(|p| p.id), Some("HL900N"));
        assert_eq!(c.storeys, 1);
        assert_eq!(c.more_needed(), 0);
        // the WC's 2,0 l/s: a stack's valve lets in more than 8 × 2,0
        // = 16 l/s (EN 12056-2); HL900N's 37 l/s do
        assert!(c.on_stack, "{c:?}");
        assert!((c.stack_ls - 2.0).abs() < 1e-9, "{c:?}");
        assert!((c.needed_ls - 16.0).abs() < 1e-9, "{c:?}");
        assert!(c.enough());
        let small = AdmittanceCheck {
            product: by_id("HL903"),
            ..c.clone()
        };
        assert!(!small.enough(), "HL903 lets in 8 l/s only");
        // half way up the stack it is no stack's top
        let (c, _) = stack_with_valve(1.1, 0.5);
        assert!(!c[0].on_top, "{c:?}");
        assert_eq!(admittance_stacks(&c), 1);
        // a stack up to 4 m with its valve 1 m under its top: its top open
        let (c, open) = stack_with_valve(4.0, 0.7);
        assert!(!c[0].on_top && open.len() == 1, "{c:?} {open:?}");
        let (_, open) = stack_with_valve(4.0, 1.0);
        assert!(open.is_empty(), "{open:?}");
    }

    #[test]
    fn a_short_stack_ending_in_the_ground_floor_gets_an_air_admittance_valve() {
        // George 2026-12-10: a stack from the ground taking in the WC,
        // ending 0,6 m over the floor, not through the roof: 1,2 m high,
        // yet a stack, its top open, under the roof an air admittance
        // valve letting in more than 8 × the WC's 2,0 l/s
        let (_, open) = stack_from(-0.6, 0.6, None);
        assert_eq!(open.len(), 1, "{open:?}");
        let u = &open[0];
        assert!(!u.through_roof, "{u:?}");
        assert_eq!(u.kind, "privzdus");
        assert!((u.needed_ls - 16.0).abs() < 1e-9, "{u:?}");
        assert_eq!(u.product.map(|p| p.id), Some("HL900N"));
        assert!((u.top.z - 0.6).abs() < 1e-9 && u.t == 1.0, "{u:?}");
        // its valve on top: vented, and checked as a stack's
        let (c, open) = stack_from(-0.6, 0.6, Some(1.0));
        assert!(open.is_empty(), "{open:?}");
        assert!(c[0].on_stack && c[0].on_top, "{c:?}");
        assert!((c[0].needed_ls - 16.0).abs() < 1e-9, "{c:?}");
    }
}
