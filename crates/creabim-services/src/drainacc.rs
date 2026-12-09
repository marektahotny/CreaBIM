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

use crate::pipe_types::{self, Fitting, PipeType};
use creabim_core::mep::Pipe;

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

/// The product of a drain valve kind ("hlavica", "privzdus", "cistiaci")
/// on the pipe `p`; none for the other kinds.
pub fn of_valve(kind: &str, p: &Pipe) -> Option<Product> {
    let d = p.outer_mm;
    let n = dn(p);
    let t = pipe_types::by_id(&p.pipe_type);
    Some(match kind {
        "hlavica" if (d - 110.0).abs() < 0.6 => Product {
            mark: format!("HL810-DN{n:.0}"),
            label: "Odvetrávacia hlavica HL810 DN110 s krytom a ochrannou manžetou (Hutterer & Lechner)"
                .into(),
            code: "HL810".into(),
        },
        "hlavica" => Product {
            mark: format!("OH-DN{n:.0}"),
            label: format!("Odvetrávacia hlavica D{d:.0}"),
            code: String::new(),
        },
        // DN110 itself, DN50 and DN75 by its own reduction
        "privzdus" if [50.0, 75.0, 110.0].iter().any(|x| (d - x).abs() < 0.6) => Product {
            mark: format!("HL900N-DN{n:.0}"),
            label: format!(
                "Privzdušňovací ventil HL900N DN110{}, 37 l/s, STN EN 12380 (Hutterer & Lechner)",
                if d < 109.0 {
                    " s redukciou DN50/75"
                } else {
                    ""
                }
            ),
            code: "HL900N".into(),
        },
        "privzdus" => Product {
            mark: format!("PV-DN{n:.0}"),
            label: format!("Privzdušňovací ventil D{d:.0}"),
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
