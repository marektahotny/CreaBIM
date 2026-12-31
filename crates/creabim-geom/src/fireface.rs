//! The combustible outer face of an outer wall (STN 92 0201-4, 4.1.3 as
//! Z3 and its correction Z3/Oa have it): a wall that meets its fire
//! resistance but whose outer side has a combustible surface able to give
//! off more than 100 MJ from 1 m² in a fire is a partly fire-open area.
//!
//! The norm gives no way of reckoning the heat; the program takes the
//! heat of the layers outside the wall's core, as the designer's sample
//! report does (Q = M·H): each layer not of reaction to fire class A1 or
//! A2, its thickness × its density × its heat value. The heat values (ČSN
//! 73 0824, table 1) and the densities for a fire load (the maker's sheet;
//! where the sheet gives a range, its top) come from the designer's
//! private table [`FIRE_HEAT_VALUE`], the limit from [`FIRE_FACE`]: no
//! value is made up here. The designer can still say yes or no by hand
//! (`Wall::fire_partial`, `Wall::fire_partial_off`).

use creabim_core::assembly::LayerFunction;
use creabim_core::fireparams::{number, ParamTable};
use creabim_core::{ElementKind, Model, Wall};
use glam::DVec2;

/// Heat values (MJ/kg) and densities for a fire load (kg/m³) of materials,
/// matched by a part of the material's name or by its category; columns
/// `key`, `H`, `rho`, `note`.
pub const FIRE_HEAT_VALUE: &str = "fire_heat_value";
/// The single values of 4.1.3 (`limit`: 100 MJ/m²); columns `key`,
/// `value`, `note`.
pub const FIRE_FACE: &str = "fire_face";

/// One combustible layer of a wall's outer side, and what it gives.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceLayer {
    pub material: String,
    /// Its reaction to fire class ("E"; empty when not stated).
    pub class: String,
    /// m.
    pub thickness: f64,
    /// kg/m³, and whether the table gave it (else the material's own).
    pub density: Option<f64>,
    pub density_from_table: bool,
    /// MJ/kg.
    pub heat: Option<f64>,
}

impl FaceLayer {
    /// MJ/m²; none where its density or heat value is missing.
    pub fn q(&self) -> Option<f64> {
        Some(self.thickness * self.density? * self.heat?)
    }
}

/// The heat a wall's outer side gives off from 1 m².
#[derive(Clone, Debug, PartialEq)]
pub struct FaceLoad {
    /// Its combustible layers, from the outside in.
    pub layers: Vec<FaceLayer>,
    /// The sum of what the layers with both values give, MJ/m².
    pub q: f64,
    /// The norm's limit, MJ/m²; none where its table is missing.
    pub limit: Option<f64>,
}

impl FaceLoad {
    /// Every layer has its density and heat value, and the limit is known.
    pub fn complete(&self) -> bool {
        self.limit.is_some() && self.layers.iter().all(|l| l.q().is_some())
    }

    /// More than the limit (4.1.3: "viac ako 100 MJ.m⁻²"); counted only
    /// when every layer is known, or when the known layers alone exceed it.
    pub fn exceeds(&self) -> bool {
        self.limit.is_some_and(|lim| self.q > lim + 1e-6)
    }

    /// "0,150 m × 18 kg/m³ × 39 MJ/kg = 105,3 MJ/m²" for each layer and
    /// the sum where there are more.
    pub fn formula(&self) -> String {
        let n = |v: f64, d: usize| format!("{v:.d$}").replace('.', ",");
        let parts: Vec<String> = self
            .layers
            .iter()
            .map(|l| {
                let rho = l.density.map_or("?".into(), |v| n(v, 1).replace(",0", ""));
                let h = l.heat.map_or("?".into(), |v| n(v, 1).replace(",0", ""));
                format!(
                    "{} {} m × {rho} kg/m³ × {h} MJ/kg",
                    l.material,
                    n(l.thickness, 3)
                )
            })
            .collect();
        format!("{} = {} MJ/m²", parts.join(" + "), n(self.q, 1))
    }

    /// The layers whose values are missing, by name.
    pub fn missing(&self) -> Vec<String> {
        self.layers
            .iter()
            .filter(|l| l.q().is_none())
            .map(|l| l.material.clone())
            .collect()
    }
}

/// How a wall's outer face stands for 4.1.3.
#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    /// No combustible layer outside the core.
    NotCombustible,
    /// The designer marked it partly fire-open, or not, by hand; with the
    /// reckoned load where there is one.
    Marked(bool, Option<FaceLoad>),
    /// Reckoned.
    Reckoned(FaceLoad),
}

impl Face {
    /// Is the wall's face (less its openings) a partly fire-open area?
    pub fn partial(&self) -> bool {
        match self {
            Face::NotCombustible => false,
            Face::Marked(on, _) => *on,
            Face::Reckoned(l) => l.exceeds(),
        }
    }

    pub fn load(&self) -> Option<&FaceLoad> {
        match self {
            Face::NotCombustible => None,
            Face::Marked(_, l) => l.as_ref(),
            Face::Reckoned(l) => Some(l),
        }
    }
}

fn table<'a>(model: &'a Model, id: &str) -> Option<&'a ParamTable> {
    crate::firerisk::table(model, id)
}

/// The row of [`FIRE_HEAT_VALUE`] for a material: the longest key that is
/// part of its name, else the one that is its category, case aside.
fn heat_row<'a>(t: &'a ParamTable, name: &str, category: &str) -> Option<&'a Vec<String>> {
    let name = name.to_lowercase();
    let category = category.trim().to_lowercase();
    let key = |r: &Vec<String>| {
        r.first()
            .map(|k| k.trim().to_lowercase())
            .unwrap_or_default()
    };
    t.rows
        .iter()
        .filter(|r| {
            let k = key(r);
            !k.is_empty() && name.contains(&k)
        })
        .max_by_key(|r| key(r).chars().count())
        .or_else(|| {
            t.rows
                .iter()
                .find(|r| !category.is_empty() && key(r) == category)
        })
}

/// The layers of a wall's assembly outside its core, from the outside in:
/// the assembly's first layer is on the wall's exterior face (its right,
/// start → end, unless flipped); where `outward` says the building's
/// outside is on the other face, the last layers are.
fn outer_layers<'a>(
    a: &'a creabim_core::Assembly,
    wall: &Wall,
    outward: Option<DVec2>,
) -> Vec<&'a creabim_core::assembly::Layer> {
    let d = (wall.end - wall.start).normalize_or_zero();
    let ext = if wall.flip { d.perp() } else { -d.perp() };
    let first_out = outward.is_none_or(|o| o.dot(ext) >= 0.0);
    let (i, j) = a.core();
    if first_out {
        a.layers[..i].iter().collect()
    } else {
        a.layers[(j + 1).min(a.layers.len())..]
            .iter()
            .rev()
            .collect()
    }
}

/// The heat the outer side of `wall` gives off; none where no layer
/// outside its core is combustible (A1/A2, or no material).
pub fn load(model: &Model, wall: &Wall, outward: Option<DVec2>) -> Option<FaceLoad> {
    let ElementKind::Assembly(a) = &model.get(wall.assembly?)?.kind else {
        return None;
    };
    let heat = table(model, FIRE_HEAT_VALUE);
    let limit = table(model, FIRE_FACE).and_then(|t| number(t.cell("limit", "value")));
    let mut layers = vec![];
    for l in outer_layers(a, wall, outward) {
        if l.function == LayerFunction::AirGap || l.thickness <= 0.0 {
            continue;
        }
        let Some(e) = l.material.and_then(|id| model.get(id)) else {
            continue;
        };
        let ElementKind::Material(m) = &e.kind else {
            continue;
        };
        let class = m.fire.trim().to_uppercase();
        if class.starts_with("A1") || class.starts_with("A2") {
            continue;
        }
        let row = heat.and_then(|t| heat_row(t, &e.name, &m.category).map(|r| (t, r)));
        let cell = |c: &str| {
            row.and_then(|(t, r)| r.get(t.column(c)?))
                .and_then(|v| number(v))
        };
        let table_rho = cell("rho");
        layers.push(FaceLayer {
            material: e.name.clone(),
            class: m.fire.trim().to_string(),
            thickness: l.thickness,
            density: table_rho.or(m.density),
            density_from_table: table_rho.is_some(),
            heat: cell("H"),
        });
    }
    if layers.is_empty() {
        return None;
    }
    let q = layers.iter().filter_map(FaceLayer::q).sum();
    Some(FaceLoad { layers, q, limit })
}

/// How the outer face of `wall` stands for 4.1.3: the designer's mark
/// first, else reckoned.
pub fn face(model: &Model, wall: &Wall, outward: Option<DVec2>) -> Face {
    let l = load(model, wall, outward);
    if wall.fire_partial {
        return Face::Marked(true, l);
    }
    if wall.fire_partial_off {
        return Face::Marked(false, l);
    }
    match l {
        Some(l) => Face::Reckoned(l),
        None => Face::NotCombustible,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Assembly, AssemblyUse, Element, ElementId, Layer, Material, Transaction};

    fn tables() -> Vec<ParamTable> {
        creabim_core::fireparams::parse(
            "#table fire_heat_value\n#norm ČSN 73 0824\n#columns key\tH\trho\tnote\n\
             Polystyrén\t39\t\tskupina\nEPS 70F\t39\t18\tlist\n\
             #table fire_face\n#norm STN 92 0201-4\n#columns key\tvalue\tnote\nlimit\t100\t4.1.3\n",
        )
    }

    /// A wall along +x (its exterior face toward -y): render, the
    /// insulation, PORFIX.
    fn model(
        insulation: (&str, &str, &str, f64),
        t: f64,
        tables: Vec<ParamTable>,
    ) -> (Model, Wall) {
        let mut m = Model::default();
        let mat = |name: &str, cat: &str, fire: &str, rho: f64| {
            let x = Material {
                category: cat.into(),
                fire: fire.into(),
                density: Some(rho),
                ..Material::default()
            };
            Element::new(name, ElementKind::Material(x))
        };
        let (render, ins, core) = (
            mat("Omietka", "", "A2-s1,d0", 1800.0),
            mat(insulation.0, insulation.1, insulation.2, insulation.3),
            mat("PORFIX", "", "A1", 440.0),
        );
        let a = Element::new(
            "Obvodová",
            ElementKind::Assembly(Assembly::new(
                AssemblyUse::Wall,
                vec![
                    Layer::new(LayerFunction::Finish, Some(render.id), 0.005),
                    Layer::new(LayerFunction::Insulation, Some(ins.id), t),
                    Layer::new(LayerFunction::Structure, Some(core.id), 0.3),
                ],
            )),
        );
        let mut w = Wall::new(
            ElementId::new(),
            DVec2::ZERO,
            DVec2::new(5.0, 0.0),
            0.305 + t,
            3.0,
        );
        w.assembly = Some(a.id);
        Transaction::new("t")
            .insert(render)
            .insert(ins)
            .insert(core)
            .insert(a)
            .apply(&mut m)
            .unwrap();
        let info = creabim_core::ProjectInfo {
            fire_params: tables,
            ..Default::default()
        };
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        (m, w)
    }

    #[test]
    fn eps_150_at_the_sheets_top_density_is_partly_open() {
        let (m, w) = model(
            ("EPS 70F – fasádny", "Polystyrén", "E", 15.0),
            0.15,
            tables(),
        );
        // exterior on the right of start → end: -y
        let l = load(&m, &w, Some(DVec2::new(0.0, -1.0))).unwrap();
        assert_eq!(l.layers.len(), 1);
        assert!((l.q - 0.15 * 18.0 * 39.0).abs() < 1e-9);
        assert!(l.exceeds() && l.complete());
        assert!(face(&m, &w, Some(DVec2::new(0.0, -1.0))).partial());
    }

    #[test]
    fn a_thinner_board_stays_under_the_limit() {
        let (m, w) = model(
            ("EPS 70F – fasádny", "Polystyrén", "E", 15.0),
            0.14,
            tables(),
        );
        let f = face(&m, &w, None);
        assert!(!f.partial());
        assert!((f.load().unwrap().q - 98.28).abs() < 1e-6);
    }

    #[test]
    fn exactly_the_limit_is_not_more_than_it() {
        let (m, w) = model(
            ("EPS 70F – fasádny", "Polystyrén", "E", 15.0),
            100.0 / (18.0 * 39.0),
            tables(),
        );
        assert!(!face(&m, &w, None).partial());
    }

    #[test]
    fn mineral_wool_gives_nothing() {
        let (m, w) = model(("Minerálna vlna", "", "A1", 110.0), 0.15, tables());
        assert_eq!(face(&m, &w, None), Face::NotCombustible);
    }

    #[test]
    fn a_material_found_by_category_takes_its_own_density() {
        let (m, w) = model(("EPS šedý", "Polystyrén", "E", 15.0), 0.2, tables());
        let l = load(&m, &w, None).unwrap();
        assert!(!l.layers[0].density_from_table);
        assert!((l.q - 0.2 * 15.0 * 39.0).abs() < 1e-9);
    }

    #[test]
    fn an_unknown_material_or_missing_tables_say_so() {
        let (m, w) = model(("Drevovláknitá doska", "", "E", 200.0), 0.1, tables());
        let l = load(&m, &w, None).unwrap();
        assert!(!l.complete() && l.missing() == ["Drevovláknitá doska"]);
        let (m, w) = model(("EPS 70F – fasádny", "Polystyrén", "E", 15.0), 0.15, vec![]);
        let l = load(&m, &w, None).unwrap();
        assert!(l.limit.is_none() && !l.exceeds());
    }

    #[test]
    fn the_layers_are_taken_from_the_face_that_looks_out() {
        let (m, w) = model(
            ("EPS 70F – fasádny", "Polystyrén", "E", 15.0),
            0.15,
            tables(),
        );
        // outside on the left: the layers after the core, none here
        assert!(load(&m, &w, Some(DVec2::new(0.0, 1.0))).is_none());
    }

    #[test]
    fn the_designers_mark_wins() {
        let (m, mut w) = model(
            ("EPS 70F – fasádny", "Polystyrén", "E", 15.0),
            0.15,
            tables(),
        );
        w.fire_partial_off = true;
        assert!(!face(&m, &w, None).partial());
        let (m, mut w) = model(("Minerálna vlna", "", "A1", 110.0), 0.15, tables());
        w.fire_partial = true;
        assert!(face(&m, &w, None).partial());
    }
}
