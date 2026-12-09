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
//! (HL810, HL901, HL903, HL21) is left out, and its body in 3D is then
//! the pipe's own.

use crate::pipe_types::{self, Fitting, PipeType};
use creabim_core::mep::Pipe;

/// What a drain accessory is: the valve kind it goes on
/// (`creabim_core::mep::VALVE_KINDS`).
pub const KINDS: [&str; 3] = ["hlavica", "privzdus", "kondenzat"];

/// A drain accessory of a maker's range: a vent head, an air admittance
/// valve, a condensate trap or funnel.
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
    /// Its installation height, mm; 0 where not printed.
    pub height_mm: f64,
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
        size_mm: None,
        height_mm: 0.0,
        material: "PP",
        standard: "",
        weight_kg: 0.27,
        ean: "9003076908103",
        about: "kryt HL810.0, manžeta HL810.1",
        source: "HL technický list HL810 (unicor.rs/pdf/hl810_en.pdf); onninen.pl HL810",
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
        size_mm: None,
        height_mm: 0.0,
        material: "ABS/PP",
        standard: "STN EN 12380, A1",
        weight_kg: 0.362,
        ean: "9003076031269",
        about: "hrdlo DN90, nátrubky DN75/110; sieťka proti hmyzu HL0901.1E",
        source: "HL technický list HL901 (unicor.rs/pdf/hl901_en.pdf); onninen.pl HL901",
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
        size_mm: None,
        height_mm: 0.0,
        material: "ABS/PP",
        standard: "STN EN 12380, A1",
        weight_kg: 0.139,
        ean: "9003076029013",
        about: "redukcia DN32/40/50, sieťka na rýchle čistenie",
        source: "HL technický list HL903 (unicor.rs/pdf/hl903_en.pdf); onninen.pl HL903",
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
        size_mm: None,
        height_mm: 0.0,
        material: "PP/ABS",
        standard: "STN EN 12380, A1; STN EN 12056-2",
        weight_kg: 0.336,
        ean: "9003076036066",
        about: "s prístupom ku kanalizácii; krycia doska zvlášť (HL905.4)",
        source: "HL vyhlásenie o parametroch č. 106 (unicor.rs/pdf/HL905N-PDF.pdf); onninen.pl HL905N.0",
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
        size_mm: None,
        height_mm: 0.0,
        material: "PP",
        standard: "DIN 19541, STN EN 1451",
        weight_kg: 0.09,
        ean: "9003076500215",
        about: "kondenzát z klimatizácií a tepelných čerpadiel, poistné ventily ohrievačov; voľný výtok",
        source: "HL technický list HL21 (media.hornbach.at as.157620693); inrusstrade.ru HL21",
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
}
