//! What a sanitary fixture is on the plumbing drawings: its mark in plan
//! (U, WC, D...) and its lines in the legend: the fixture and its tap,
//! its size, its trap and how it is connected, with the sizes of its
//! pipes. Ported from PilonDesigner's `fixturespec.ts`.
//!
//! The legend is taken from the plan (George 2026-12-04: "legenda musí
//! preberať z pôdorysu"): the angle valves counted on the pipes drawn to
//! the fixture, the sizes of those pipes as the plan labels them
//! ("SV 18x2", "DN50"), and the trap for that waste size. Only where no
//! pipe is drawn yet does it fall back to the connector's DN (water) and
//! the size the drainage calculation would give (waste: STN EN 12056-2,
//! the larger of the fixture's rule and its connector).
//!
//! Products named, each from its maker's catalogue:
//! - traps: HL Hutterer & Lechner — HL 134/40, HL 134/50 concealed
//!   washbasin trap (DN 40 / DN 50, 0,38 l/s) with elbow HL 134.1K
//!   DN 32 × 5/4"; HL 100/40, HL 100/50 sink trap with appliance hose
//!   connector; HL 404 concealed trap for a washing machine or
//!   dishwasher DN 40/50; HL 514 shower-tray trap DN 40/50 × 1½" with
//!   hair stop, 50 mm water seal, 0,58 l/s, for a tray with a 50 mm
//!   waste (George 2026-12-05: "vanička má odtok 50"); HL 555N
//!   bath waste and overflow DN 40/50 (0,67 l/s);
//! - valves: SCHELL COMFORT angle valve 04 991 06 99, G 1/2" × G 3/8"
//!   (a basin's or sink's mixer hoses), SCHELL COMFORT appliance valve
//!   03 549 06 99, G 1/2" × G 3/4" with EN 1717 HD backflow protection
//!   (a washing machine's or dishwasher's hose);
//! - JIKA WC system H8956520000001: drain elbow DN 90/110, water to the
//!   cistern R 1/2" in the module.

use creabim_core::fixture::{self, ConnKind};
use creabim_core::mep::Pipe;
use creabim_core::{Element, ElementId, ElementKind, Model};
use glam::DVec3;

/// A fixture type's mark and description.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixtureSpec {
    /// Its mark on the drawing.
    pub mark: String,
    /// The fixture and its tap.
    pub description: String,
    pub size: String,
    /// Its trap.
    pub trap: String,
    /// Its valves and the sizes of its pipes.
    pub connection: String,
}

/// What kind of fixture the family `f` (lower case) is, for its trap
/// and valves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    HungWc,
    Wc,
    SmallBasin,
    Dishwasher,
    Basin,
    Sink,
    Washer,
    Dryer,
    Shower,
    Bath,
    Tap,
}

fn kind_of(f: &str) -> Option<Kind> {
    let has = |s: &str| f.contains(s);
    Some(if has("závesné wc") {
        Kind::HungWc
    } else if has("wc") || has("záchod") {
        Kind::Wc
    } else if has("umývadielko") || has("umývatko") {
        Kind::SmallBasin
    } else if has("umývačka") {
        Kind::Dishwasher
    } else if has("umýv") {
        Kind::Basin
    } else if has("drez") {
        Kind::Sink
    } else if has("práčka") {
        Kind::Washer
    } else if has("sušičk") {
        Kind::Dryer
    } else if has("sprch") {
        Kind::Shower
    } else if has("vaň") {
        Kind::Bath
    } else if has("výtok") {
        Kind::Tap
    } else {
        return None;
    })
}

/// (mark, description) of a kind.
fn usual(k: Kind) -> (&'static str, &'static str) {
    match k {
        Kind::HungWc => (
            "WC",
            "Závesné WC, podomietkový inštalačný modul s nádržkou a ovládaním spredu, sedadlo s pomalým zatváraním",
        ),
        Kind::Wc => (
            "WC",
            "Stojace kombi WC s nádržkou, sedadlo s pomalým zatváraním",
        ),
        Kind::SmallBasin => ("UM", "Keramické umývatko, stojanková jednopáková batéria"),
        Kind::Dishwasher => ("UR", "Umývačka riadu"),
        Kind::Basin => ("U", "Keramické umývadlo, stojanková jednopáková batéria"),
        Kind::Sink => ("D", "Nerezový drez, stojanková jednopáková batéria"),
        Kind::Washer => ("P", "Automatická práčka"),
        Kind::Dryer => ("SU", "Sušička prádla"),
        Kind::Shower => ("S", "Sprchový kút, nástenná jednopáková sprchová batéria"),
        Kind::Bath => ("V", "Vaňa, nástenná jednopáková vaňová batéria"),
        Kind::Tap => ("VV", "Výtokový ventil s hadicovou prípojkou"),
    }
}

/// The trap of a kind on a waste of `dn`, by the HL catalogue (see the
/// module's notes); a WC's is in its pan.
fn trap(k: Kind, dn: f64) -> String {
    let d = if dn >= 50.0 { 50 } else { 40 };
    match k {
        Kind::HungWc | Kind::Wc => "zápachová uzávierka v mise".into(),
        Kind::Basin | Kind::SmallBasin => {
            format!(
                "zápachová uzávierka HL 134/{d} (podomietková) + koleno HL 134.1K DN 32 × 5/4\""
            )
        }
        Kind::Sink => format!("zápachová uzávierka HL 100/{d} s prípojkou pre umývačku"),
        Kind::Washer | Kind::Dishwasher | Kind::Dryer => {
            "podomietková zápachová uzávierka HL 404 – DN 40/50".into()
        }
        // a tray with a 50 mm waste (George 2026-12-05)
        Kind::Shower => "zápachová uzávierka HL 514 – DN 40/50 (vanička s odtokom Ø 50 mm)".into(),
        Kind::Bath => "odpadová a prepadová súprava HL 555N – DN 40/50".into(),
        Kind::Tap => String::new(),
    }
}

/// `n` valves of a kind at its water connectors, as the legend writes
/// them; none where it takes none.
fn valves(k: Kind, n: usize) -> String {
    if n == 0 {
        return String::new();
    }
    let each = match k {
        Kind::HungWc => return format!("{} rohový ventil G 1/2\" v module", count(n)),
        Kind::Wc | Kind::Basin | Kind::SmallBasin | Kind::Sink => {
            "rohový ventil SCHELL COMFORT 04 991 06 99, G 1/2\" × G 3/8\""
        }
        Kind::Washer | Kind::Dishwasher => {
            "prístrojový ventil SCHELL COMFORT 03 549 06 99, G 1/2\" × G 3/4\" (EN 1717 HD)"
        }
        _ => "rohový ventil G 1/2\"",
    };
    format!("{} {each}", count(n))
}

fn count(n: usize) -> String {
    format!("{n}×")
}

/// How many angle valves a kind takes where the plan does not say yet:
/// one on each water connector.
fn usual_valves(k: Kind, family: &str) -> usize {
    if !creabim_core::autovalves::uses_angle_valve(family) || k == Kind::Tap {
        return 0;
    }
    fixture::local_connectors(family, None)
        .iter()
        .filter(|c| matches!(c.kind, ConnKind::SV | ConnKind::TV))
        .count()
}

/// The waste size the drainage calculation gives a fixture of
/// `family`: its rule's DN (STN EN 12056-2) or its connector's, the
/// larger, as [`crate::sanitary`] sizes it.
fn usual_waste(family: &str, connector: f64) -> f64 {
    let s = crate::settings::Settings::default();
    let rule = crate::fixtures::match_fixture(&s.fixtures, &s.unknown_fixture, family, "");
    rule.drain_dn.max(connector)
}

/// A number as the plan writes it: whole, else one decimal.
fn n(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

/// A pipe's size as the plan's label writes it (`creabim_geom::mep::
/// pipe_text`): water "18x2", "18x2i" insulated; waste "DN 50".
fn size_text(p: &Pipe) -> String {
    let i = if p.insulation() > 0.0 { "i" } else { "" };
    match p.system.as_str() {
        "SV" | "TV" | "C" => format!(
            "{}x{}{i}",
            n(p.outer_mm),
            n((p.outer_mm - p.inner_mm).max(0.0) / 2.0)
        ),
        _ => format!("DN {}{i}", n(p.nominal_mm)),
    }
}

/// What the plan has at a fixture's connectors: the pipe drawn to each
/// (by kind) and the angle valves on those pipes.
struct Drawn<'a> {
    pipes: Vec<(ConnKind, &'a Pipe)>,
    angle_valves: usize,
}

/// How near a pipe's end must come to a connector to join it, m: as the
/// network of the calculations takes it.
const REACH: f64 = 0.03;

fn drawn<'a>(model: &'a Model, e: &Element) -> Drawn<'a> {
    let mut out = Drawn {
        pipes: vec![],
        angle_valves: 0,
    };
    let ElementKind::Object(o) = &e.kind else {
        return out;
    };
    let z = |level: ElementId| model.level(level).map_or(0.0, |l| l.elevation);
    let floor = z(o.level);
    for c in fixture::connectors(model, e) {
        if !matches!(c.kind, ConnKind::SV | ConnKind::TV | ConnKind::K) {
            continue;
        }
        let at = c.at + DVec3::Z * floor;
        let near = model
            .iter()
            .filter_map(|p| match &p.kind {
                ElementKind::Pipe(pipe) if pipe.system == c.kind.code() => {
                    let lift = DVec3::Z * z(pipe.level);
                    let d = (pipe.start + lift)
                        .distance(at)
                        .min((pipe.end + lift).distance(at));
                    (d <= REACH).then_some((p.id, pipe, d))
                }
                _ => None,
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let Some((id, pipe, _)) = near else {
            continue;
        };
        out.pipes.push((c.kind, pipe));
        if c.kind != ConnKind::K {
            out.angle_valves += model
                .iter()
                .filter(|v| matches!(&v.kind, ElementKind::Valve(v) if v.pipe == id && v.kind == "rohovy"))
                .count();
        }
    }
    out
}

/// The usual description of a fixture of `family`, before any pipe is
/// drawn to it: its size from its shape, its water pipes' DN from its
/// connectors, its waste's from the drainage rule.
pub fn default_spec(family: &str) -> FixtureSpec {
    spec_of(family, None)
}

/// The description of a fixture of `family`, with what the plan has at
/// it where given.
fn spec_of(family: &str, plan: Option<&Drawn>) -> FixtureSpec {
    let f = family.to_lowercase();
    let kind = kind_of(&f);
    let sh = fixture::shape(family, None);
    let conns = fixture::local_connectors(family, None);
    let dn = |k: ConnKind| conns.iter().find(|c| c.kind == k).map(|c| c.dn);
    let drawn =
        |k: ConnKind| plan.and_then(|p| p.pipes.iter().find(|(c, _)| *c == k).map(|(_, p)| *p));
    // waste: the pipe drawn, else what the calculation would make it
    let waste = dn(ConnKind::K).map(|c| match drawn(ConnKind::K) {
        Some(p) => (p.nominal_mm, size_text(p)),
        None => {
            let d = usual_waste(family, c);
            (d, format!("DN {}", n(d)))
        }
    });
    let dims: Vec<String> = [(ConnKind::SV, "SV"), (ConnKind::TV, "TV")]
        .into_iter()
        .filter_map(|(k, text)| {
            let c = dn(k)?;
            Some(match drawn(k) {
                Some(p) => format!("{text} {}", size_text(p)),
                None => format!("{text} DN {c:.0}"),
            })
        })
        .chain(waste.as_ref().map(|(_, t)| format!("odpad {t}")))
        .collect();
    let dims = dims.join(", ");
    let (mark, description, trap, valves) = match kind {
        Some(k) => {
            let (m, d) = usual(k);
            // valves: those on the pipes drawn; the usual ones before any
            let water_drawn = plan.is_some_and(|p| p.pipes.iter().any(|(c, _)| *c != ConnKind::K));
            let n = match plan {
                Some(p) if water_drawn => p.angle_valves,
                _ => usual_valves(k, family),
            };
            let t = waste.as_ref().map_or(String::new(), |(d, _)| trap(k, *d));
            (m.to_string(), d.to_string(), t, valves(k, n))
        }
        None => (
            family.chars().take(2).collect::<String>().to_uppercase(),
            family.to_string(),
            String::new(),
            String::new(),
        ),
    };
    FixtureSpec {
        mark,
        description,
        size: format!("{:.0}×{:.0} mm", sh.width * 1000.0, sh.depth * 1000.0),
        trap,
        connection: [valves.as_str(), dims.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
    }
}

/// The description of a maker's product from the catalogue (its type's
/// catalogue key), by its technical sheet; none for a generic fixture.
pub fn product_spec(key: Option<&str>, family: &str) -> Option<FixtureSpec> {
    product_of(key, spec_of(family, None))
}

fn product_of(key: Option<&str>, base: FixtureSpec) -> Option<FixtureSpec> {
    let key = key?.rsplit('/').next()?;
    let (description, size, trap) = match key {
        "jika-basin-lyra-plus-400" => (
            "Umývadielko JIKA Lyra Plus H8153800001041, závesné, s jednopákovou stojankovou batériou",
            "400×340 mm",
            "sifón fľašový G 5/4\" × DN 32",
        ),
        "jika-basin-cubito-450" => (
            "Umývadielko asymetrické JIKA Cubito H8114240001061, batéria vpravo, s jednopákovou stojankovou batériou",
            "450×250 mm",
            "sifón umývadlový G 5/4\" × DN 32 (JIKA H3742F07160001)",
        ),
        "jika-wc-deep-modul" => (
            "Závesný klozet JIKA Deep Rimless H8206160000001 na podomietkovom module JIKA WC system H8956520000001 v predstene, ovládacie tlačidlo JIKA PL3",
            "360×510 mm",
            "zápachová uzávierka v mise, odpadové koleno modulu DN 90/110",
        ),
        _ => return None,
    };
    Some(FixtureSpec {
        description: description.into(),
        size: size.into(),
        trap: if trap.is_empty() {
            base.trap.clone()
        } else {
            trap.into()
        },
        ..base
    })
}

/// A placed fixture's description, as the plan has it.
pub fn placed_spec(model: &Model, e: &Element, family: &str) -> FixtureSpec {
    let plan = drawn(model, e);
    let base = spec_of(family, Some(&plan));
    let key = creabim_core::objects::type_of(model, e).and_then(|t| t.catalogue.as_deref());
    if let Some(spec) = product_of(key, base.clone()) {
        return spec;
    }
    // an object of the element library: the product as its type's
    // description gives it (from the library's file)
    if key.is_some_and(|k| k.starts_with(crate::extlib::OBJECT_PREFIX)) {
        let description = e
            .of_type
            .as_ref()
            .and_then(|t| model.get(t.id))
            .and_then(|t| match &t.kind {
                creabim_core::ElementKind::ElementType(ty) => Some(ty.description.trim()),
                _ => None,
            })
            .filter(|d| !d.is_empty());
        if let Some(d) = description {
            return FixtureSpec {
                description: d.to_string(),
                ..base
            };
        }
    }
    base
}

/// A row of the legend: a type, how many there are and which.
#[derive(Clone, Debug, PartialEq)]
pub struct LegendRow {
    pub family: &'static str,
    pub spec: FixtureSpec,
    pub fixtures: Vec<ElementId>,
}

/// The legend of the sanitary fixtures placed (on `level` only, if
/// given), by mark; heaters, manifolds and fan-coils are not in it.
pub fn legend(model: &Model, level: Option<ElementId>) -> Vec<LegendRow> {
    let mut rows: Vec<LegendRow> = vec![];
    for e in model.iter() {
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        if level.is_some_and(|l| l != o.level) {
            continue;
        }
        let Some(family) = fixture::family_of(model, e) else {
            continue;
        };
        if !fixture::is_sanitary(family) {
            continue;
        }
        let spec = placed_spec(model, e, family);
        // the same description is one row
        match rows.iter_mut().find(|r| r.spec == spec) {
            Some(r) => r.fixtures.push(e.id),
            None => rows.push(LegendRow {
                family,
                spec,
                fixtures: vec![e.id],
            }),
        }
    }
    rows.sort_by(|a, b| {
        a.spec
            .mark
            .cmp(&b.spec.mark)
            .then(a.spec.description.cmp(&b.spec.description))
    });
    rows
}

/// A type's lines in the legend: the fixture and its size, then its trap
/// and its connection, each after a dash.
pub fn legend_lines(s: &FixtureSpec) -> Vec<String> {
    let mut lines = vec![if s.size.is_empty() {
        s.description.clone()
    } else {
        format!("{} {}", s.description, s.size)
    }];
    lines.extend(
        [&s.trap, &s.connection]
            .into_iter()
            .filter(|l| !l.is_empty())
            .map(|l| format!("- {l}")),
    );
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec2;

    #[test]
    fn the_usual_descriptions_are_pilon_designers() {
        let u = default_spec("Umývadlo");
        assert_eq!(u.mark, "U");
        assert_eq!(u.size, "600×460 mm");
        // before any pipe is drawn: a valve on each water connector, the
        // waste the drainage calculation would make it
        assert_eq!(
            u.connection,
            "2× rohový ventil SCHELL COMFORT 04 991 06 99, G 1/2\" × G 3/8\" · SV DN 15, TV DN 15, odpad DN 40"
        );
        assert!(u.trap.starts_with("zápachová uzávierka HL 134/40"));
        // a bath, a washing machine and a dishwasher drain into DN 50 (the
        // calculation's rule), not their connectors' DN 40
        for f in ["Vaňa", "Práčka", "Umývačka riadu"] {
            assert!(default_spec(f).connection.ends_with("odpad DN 50"), "{f}");
        }
        assert!(default_spec("Vaňa").trap.contains("HL 555N"));
        assert!(default_spec("Sprcha").trap.contains("HL 514 – DN 40/50"));
        assert_eq!(default_spec("Umývačka riadu").mark, "UR");
        assert_eq!(default_spec("Kuchynský drez").mark, "D");
        let wc = default_spec("Závesné WC s podomietkovou nádržkou");
        assert_eq!(wc.mark, "WC");
        assert!(wc.description.starts_with("Závesné WC"));
        assert!(default_spec("WC s nádržkou")
            .description
            .starts_with("Stojace"));
        // what has no usual text is named by its family
        let b = default_spec("Bidet");
        assert_eq!((b.mark.as_str(), b.description.as_str()), ("BI", "Bidet"));
        assert_eq!(legend_lines(&u).len(), 3);
        let jika = product_spec(Some("starter/jika-basin-cubito-450"), "Umývadlo").unwrap();
        assert_eq!(
            (jika.mark.as_str(), jika.size.as_str()),
            ("U", "450×250 mm")
        );
        assert!(jika.description.contains("H8114240001061"));
        assert!(product_spec(Some("starter/washbasin"), "Umývadlo").is_none());
    }

    #[test]
    fn the_legend_counts_the_fixtures_placed() {
        let mut doc = creabim_core::Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let was: usize = legend(doc.model(), None)
            .iter()
            .map(|r| r.fixtures.len())
            .sum();
        for (key, x) in [
            ("starter/washbasin", 2.0),
            ("starter/washbasin", 3.0),
            ("starter/pd-zavesne-wc-s-podomietkovou-nadrzkou", 4.0),
        ] {
            let c = creabim_core::catalogue::starter(key).expect(key);
            let (tx, _) =
                creabim_core::objects::place(doc.model(), &c, level, DVec2::new(x, 3.0), 0.0);
            doc.commit(tx).unwrap();
        }
        let rows = legend(doc.model(), None);
        assert_eq!(
            rows.iter().map(|r| r.fixtures.len()).sum::<usize>(),
            was + 3
        );
        let wc = rows
            .iter()
            .find(|r| r.family == "Závesné WC s podomietkovou nádržkou")
            .unwrap();
        assert_eq!(wc.fixtures.len(), 1);
        assert!(rows
            .iter()
            .any(|r| r.spec.mark == "U" && r.fixtures.len() >= 2));
        // heaters are not in it
        assert!(rows.iter().all(|r| fixture::is_sanitary(r.family)));
    }

    #[test]
    fn the_legend_takes_valves_and_sizes_from_the_plan() {
        use creabim_core::mep::Valve;
        use creabim_core::{Element, Transaction};
        let mut doc = creabim_core::Document::from_model(creabim_core::sample::sample_house());
        let level = doc
            .model()
            .levels()
            .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
            .unwrap()
            .0
            .id;
        let c = creabim_core::catalogue::starter("starter/washbasin").unwrap();
        let (tx, id) =
            creabim_core::objects::place(doc.model(), &c, level, DVec2::new(20.0, 20.0), 0.0);
        doc.commit(tx).unwrap();
        let e = doc.model().get(id).unwrap().clone();
        let conns = fixture::connectors(doc.model(), &e);
        let at = |k: ConnKind| conns.iter().find(|c| c.kind == k).unwrap().at;
        let pipe = |system: &str, end: DVec3, outer: f64, inner: f64| {
            Element::new(
                "pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: system.into(),
                    start: end - DVec3::new(0.0, 0.0, 0.4),
                    end,
                    pipe_type: "HERZ".into(),
                    nominal_mm: outer,
                    outer_mm: outer,
                    inner_mm: inner,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: true,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                }),
            )
        };
        let sv = pipe("SV", at(ConnKind::SV), 18.0, 14.0);
        let tv = pipe("TV", at(ConnKind::TV), 18.0, 14.0);
        let k = pipe("K", at(ConnKind::K), 50.0, 46.4);
        let valve = Element::new("v", ElementKind::Valve(Valve::new(sv.id, 0.8, "rohovy")));
        let tx = Transaction::new("pipes")
            .insert(sv)
            .insert(tv)
            .insert(k)
            .insert(valve);
        doc.commit(tx).unwrap();
        let e = doc.model().get(id).unwrap();
        let s = placed_spec(doc.model(), e, "Umývadlo");
        // one valve drawn, so one in the legend; the sizes as the plan
        // labels them; the trap for the DN 50 waste drawn
        assert_eq!(
            s.connection,
            "1× rohový ventil SCHELL COMFORT 04 991 06 99, G 1/2\" × G 3/8\" · SV 18x2, TV 18x2, odpad DN 50"
        );
        assert!(
            s.trap.starts_with("zápachová uzávierka HL 134/50"),
            "{}",
            s.trap
        );
    }
}
