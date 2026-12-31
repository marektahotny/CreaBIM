//! Classification by the data standard for buildings (Datový standard
//! staveb, DSS, as the Czech Agency for Standardisation publishes it in
//! comBIMe): which data template (class) each element belongs to and
//! which properties that class asks for in each phase of the project.
//!
//! The standard is read as the DSS viewer gives it (`dss.json`, George
//! 2026-12-11: https://dss.ardit.cz/dss.json); the classes CreaBIM's
//! elements fall into and the Slovak names of the properties are in
//! `preklad.json`. Both are built in and may be newer in the folder `DSS`
//! beside the program ([`set_dir`]): a new standard is a new file there,
//! not a new program. Each element
//! gets its class from what it is (a load-bearing wall, a WC pan, a cold
//! water pipe...); the designer can pick another one. Values the model
//! knows (lengths, areas, DN, the system, calculation results) are filled
//! in by themselves; the rest are typed in and kept in one element of
//! the model ([`DssData`]), like the calculation results.

use crate::{ElementId, ElementKind, Model, Transaction};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// What a property's value is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    Text,
    Number,
    Integer,
    Bool,
    Date,
}

impl PropKind {
    pub fn label(self) -> &'static str {
        match self {
            PropKind::Text => "text",
            PropKind::Number => "číslo",
            PropKind::Integer => "celé číslo",
            PropKind::Bool => "áno/nie",
            PropKind::Date => "dátum",
        }
    }
}

/// A property of the standard.
#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub index: usize,
    /// Its name, in Slovak ("menovitý priemer").
    pub name: &'static str,
    pub kind: PropKind,
    /// The units the standard allows, the first one CreaBIM writes.
    pub units: Vec<&'static str>,
}

impl Prop {
    /// The unit CreaBIM writes it in: metres, square and cubic metres
    /// where the standard allows them, else its first.
    pub fn unit(&self) -> &'static str {
        // diameters, bores and thicknesses in millimetres, as drawn
        let small = ["priemer", "svetlosť", "hrúbka"]
            .iter()
            .any(|w| self.name.contains(w));
        if small && self.units.contains(&"mm") {
            return "mm";
        }
        // a pipe's pressure in bar, as its maker gives it
        if self.name == "menovitý tlak" && self.units.contains(&"bar") {
            return "bar";
        }
        ["m", "m²", "m³"]
            .into_iter()
            .find(|u| self.units.contains(u))
            .or_else(|| self.units.first().copied())
            .unwrap_or("")
    }
}

/// Which part of the standard a class is from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// A construction entity: the building.
    Entity,
    /// A built space: a room.
    Space,
    /// A technical system: a pipe network, the wiring.
    System,
    /// A component: a wall, a door, a valve, a WC pan...
    Component,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::Entity => "Stavebné entity",
            Group::Space => "Vybudované priestory",
            Group::System => "Technické systémy",
            Group::Component => "Komponenty",
        }
    }
}

/// A phase of the project the standard asks for properties in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// For the building permit.
    Permit,
    /// For building it.
    Build,
    /// For running it.
    Operate,
}

impl Phase {
    pub const ALL: [Phase; 3] = [Phase::Permit, Phase::Build, Phase::Operate];
    pub fn label(self) -> &'static str {
        match self {
            Phase::Permit => "povolenie",
            Phase::Build => "realizácia",
            Phase::Operate => "užívanie",
        }
    }
}

/// The phases a stage of documentation answers for (George, 2026-11-19):
/// the building intention and the notified project for the permit, the
/// project and the execution project for building, the intention with
/// the project both. Without a stage, the permit's.
pub fn phases_of_stage(code: Option<&str>) -> Vec<Phase> {
    match code {
        Some("SZP") | Some("PSO") | Some("SZZ") => vec![Phase::Permit],
        Some("PSP") | Some("VPP") | Some("PSZ") => vec![Phase::Build],
        Some("SZP/PSP") => vec![Phase::Permit, Phase::Build],
        _ => vec![Phase::Permit],
    }
}

/// The project's phases, from the stage its information names.
pub fn project_phases(model: &Model) -> Vec<Phase> {
    let code = model
        .project_info()
        .and_then(|(_, p)| crate::project::stage_code(&p.status));
    phases_of_stage(code)
}

/// A class (data template) of the standard.
#[derive(Clone, Debug, PartialEq)]
pub struct Class {
    /// Its code ("ULM001").
    pub code: &'static str,
    pub group: Group,
    /// The IFC entity and predefined type the standard pairs it with, as
    /// one word ("IfcWallPARTITIONING"); empty when it names none.
    pub ifc: &'static str,
    /// Its name, in Slovak.
    pub name: &'static str,
    /// The template's own properties.
    pub props: Vec<usize>,
    /// The properties asked for in each phase.
    pub permit: Vec<usize>,
    pub build: Vec<usize>,
    pub operate: Vec<usize>,
}

impl Class {
    /// The IFC entity and the predefined type, if one is named.
    pub fn ifc_entity(&self) -> (&'static str, Option<&'static str>) {
        let s = self.ifc;
        // the predefined type is the run of capitals at the end
        let cut = s
            .char_indices()
            .collect::<Vec<_>>()
            .windows(2)
            .find(|w| w[0].1.is_ascii_uppercase() && w[1].1.is_ascii_uppercase())
            .map(|w| w[0].0);
        match cut {
            Some(i) if i > 3 => (&s[..i], Some(&s[i..])),
            _ => (s, None),
        }
    }

    /// The properties asked for in `phases`, each once, in the
    /// standard's order.
    pub fn required(&self, phases: &[Phase]) -> Vec<&'static Prop> {
        let mut out: Vec<usize> = Vec::new();
        for ph in phases {
            let list = match ph {
                Phase::Permit => &self.permit,
                Phase::Build => &self.build,
                Phase::Operate => &self.operate,
            };
            for i in list {
                if !out.contains(i) {
                    out.push(*i);
                }
            }
        }
        out.into_iter().filter_map(prop).collect()
    }

    /// Every property it knows: its own and those of every phase.
    pub fn all_props(&self) -> Vec<&'static Prop> {
        let mut out: Vec<usize> = self.props.clone();
        for i in self.permit.iter().chain(&self.build).chain(&self.operate) {
            if !out.contains(i) {
                out.push(*i);
            }
        }
        out.into_iter().filter_map(prop).collect()
    }

    /// The indexes of every property it knows, each once.
    fn all_prop_indexes(&self) -> Vec<usize> {
        let mut out: Vec<usize> = self.props.clone();
        for i in self.permit.iter().chain(&self.build).chain(&self.operate) {
            if !out.contains(i) {
                out.push(*i);
            }
        }
        out
    }

    /// "ULM001 stena nosná".
    pub fn title(&self) -> String {
        format!("{} {}", self.code, self.name)
    }
}

struct Tables {
    props: Vec<Prop>,
    /// Each property's place in `props`, by its name.
    by_name: std::collections::HashMap<&'static str, usize>,
    classes: Vec<Class>,
    /// Earlier names of properties, each with the name it has now: a
    /// value typed in under the earlier name is read under the new one.
    aliases: Vec<(&'static str, &'static str)>,
    /// Earlier codes of classes, each with its code now.
    class_aliases: Vec<(&'static str, &'static str)>,
    /// Where the standard and the translation were read from, in words.
    source: String,
    /// The day the standard in use was taken from comBIMe.
    edition: String,
}

/// The standard as the DSS viewer gives it (`dss.json`, George
/// 2026-12-11: https://dss.ardit.cz/dss.json), read as it is.
#[derive(Deserialize)]
struct Standard {
    #[serde(default)]
    stazeno: String,
    vlastnosti: Vec<StdProp>,
    skupiny: Vec<StdGroup>,
}

#[derive(Deserialize)]
struct StdProp {
    n: String,
    #[serde(default)]
    t: String,
    #[serde(default)]
    j: Vec<String>,
}

#[derive(Deserialize)]
struct StdGroup {
    klic: String,
    #[serde(default)]
    sablony: Vec<StdTemplate>,
}

#[derive(Deserialize)]
struct StdTemplate {
    k: String,
    #[serde(default)]
    i: String,
    #[serde(default)]
    v: Vec<usize>,
    #[serde(default)]
    ip: Vec<usize>,
    #[serde(default)]
    iv: Vec<usize>,
    #[serde(default)]
    fm: Vec<usize>,
    /// A template of SFDI (the road builders' dictionary), whose codes
    /// may be the same as those of the standard's.
    #[serde(default)]
    sf: Option<serde_json::Value>,
}

/// CreaBIM's part (`preklad.json`): the classes it uses and the Slovak
/// names of the standard's properties.
#[derive(Deserialize)]
struct Local {
    #[serde(default)]
    verzia: String,
    /// The group's key in the standard by the letter of `triedy`.
    skupiny: std::collections::HashMap<String, String>,
    #[serde(default)]
    jednotky: std::collections::HashMap<String, String>,
    triedy: Vec<LocalClass>,
    /// Czech name → Slovak name.
    #[serde(default)]
    vlastnosti: std::collections::HashMap<String, String>,
    /// Earlier Slovak name → the name now.
    #[serde(default)]
    aliasy: std::collections::BTreeMap<String, String>,
    /// Earlier code of a class → its code now (a class picked by hand in
    /// a project of an earlier standard).
    #[serde(default)]
    aliasy_tried: std::collections::BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct LocalClass {
    kod: String,
    skupina: String,
    nazov: String,
    /// The IFC entity where the standard's own is not one (it names only
    /// the predefined type of a distribution system).
    #[serde(default)]
    ifc: Option<String>,
}

/// The standard and the translation built into the program.
const BUILT_IN_STANDARD: &str = include_str!("dss.json");
const BUILT_IN_LOCAL: &str = include_str!("preklad.json");

/// The files of the folder `DSS` beside the program.
pub const STANDARD_FILE: &str = "dss.json";
pub const LOCAL_FILE: &str = "preklad.json";

static DIR: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();

/// The folder the standard is read from as well as the program's own
/// copy (George 2026-12-11: a folder `DSS` beside the program), set once
/// as the program starts: a newer `dss.json` downloaded into it takes
/// effect without a new program. Returns false when it was set already.
pub fn set_dir(dir: Option<std::path::PathBuf>) -> bool {
    DIR.set(dir).is_ok()
}

/// The folder `DSS` beside the program, or the one the variable
/// `CREABIM_DSS` names (tests, dev shots).
pub fn folder_beside_program() -> Option<std::path::PathBuf> {
    if let Some(v) = std::env::var_os("CREABIM_DSS") {
        return Some(v.into());
    }
    Some(std::env::current_exe().ok()?.parent()?.join("DSS"))
}

/// The folder set, else the one the variable `CREABIM_DSS` names.
pub fn dir() -> Option<&'static std::path::Path> {
    DIR.get_or_init(|| std::env::var_os("CREABIM_DSS").map(Into::into))
        .as_deref()
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// A file of the folder that reads as `T`, with its text; why not, else.
fn from_dir<T: serde::de::DeserializeOwned>(name: &str) -> Option<Result<T, String>> {
    let path = dir()?.join(name);
    let text = std::fs::read_to_string(&path).ok()?;
    Some(
        serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("{}: {e}", path.display())),
    )
}

/// Build the tables from a standard and a translation.
fn build(std: &Standard, local: &Local) -> Tables {
    let unit = |u: &String| -> &'static str {
        leak(local.jednotky.get(u).cloned().unwrap_or_else(|| u.clone()))
    };
    let mut props = Vec::with_capacity(std.vlastnosti.len());
    for (index, p) in std.vlastnosti.iter().enumerate() {
        let units: Vec<&'static str> = p.j.iter().map(unit).collect();
        let kind = match p.t.as_str() {
            "číslo" => PropKind::Number,
            "celé číslo" => PropKind::Integer,
            "ano/ne" => PropKind::Bool,
            "datum" => PropKind::Date,
            "text" => PropKind::Text,
            // no type given: a number where it has units
            _ if !units.is_empty() => PropKind::Number,
            _ => PropKind::Text,
        };
        let name = local.vlastnosti.get(&p.n).unwrap_or(&p.n);
        props.push(Prop {
            index,
            name: leak(name.clone()),
            kind,
            units,
        });
    }
    let mut by_name = std::collections::HashMap::new();
    for (i, p) in props.iter().enumerate() {
        by_name.entry(p.name).or_insert(i);
    }
    let known =
        |l: &[usize]| -> Vec<usize> { l.iter().copied().filter(|i| *i < props.len()).collect() };
    let mut classes = Vec::with_capacity(local.triedy.len());
    for c in &local.triedy {
        let group = match c.skupina.as_str() {
            "E" => Group::Entity,
            "P" => Group::Space,
            "S" => Group::System,
            _ => Group::Component,
        };
        let key = local.skupiny.get(&c.skupina);
        let t = std
            .skupiny
            .iter()
            .filter(|g| Some(&g.klic) == key)
            .flat_map(|g| &g.sablony)
            .find(|t| t.k == c.kod && t.sf.is_none());
        let empty = vec![];
        let (ifc, v, ip, iv, fm) = match t {
            Some(t) => (t.i.as_str(), &t.v, &t.ip, &t.iv, &t.fm),
            None => ("", &empty, &empty, &empty, &empty),
        };
        classes.push(Class {
            code: leak(c.kod.clone()),
            group,
            ifc: leak(c.ifc.clone().unwrap_or_else(|| ifc.to_string())),
            name: leak(c.nazov.clone()),
            props: known(v),
            permit: known(ip),
            build: known(iv),
            operate: known(fm),
        });
    }
    let aliases = local
        .aliasy
        .iter()
        .map(|(a, b)| (leak(a.clone()), leak(b.clone())))
        .collect();
    let class_aliases = local
        .aliasy_tried
        .iter()
        .map(|(a, b)| (leak(a.clone()), leak(b.clone())))
        .collect();
    Tables {
        props,
        by_name,
        classes,
        aliases,
        class_aliases,
        source: String::new(),
        edition: std.stazeno.clone(),
    }
}

/// The standard and the translation in use: the folder's where newer
/// than the program's own; with where each came from and what could not
/// be read.
fn chosen() -> (Standard, Local, String, String, Vec<String>) {
    let mut std: Standard =
        serde_json::from_str(BUILT_IN_STANDARD).expect("the built-in DSS reads");
    let mut local: Local =
        serde_json::from_str(BUILT_IN_LOCAL).expect("the built-in DSS translation reads");
    let mut words = vec![];
    let mut std_from = "v programe".to_string();
    let mut local_from = "v programe".to_string();
    let folder = || {
        format!(
            "z priečinka {}",
            dir().map(|d| d.display().to_string()).unwrap_or_default()
        )
    };
    match from_dir::<Standard>(STANDARD_FILE) {
        Some(Ok(s)) if s.stazeno > std.stazeno && !s.vlastnosti.is_empty() => {
            std = s;
            std_from = folder();
        }
        Some(Err(e)) => words.push(format!("súbor sa nedá prečítať: {e}")),
        _ => {}
    }
    match from_dir::<Local>(LOCAL_FILE) {
        Some(Ok(l)) if l.verzia > local.verzia && !l.triedy.is_empty() => {
            local = l;
            local_from = folder();
        }
        Some(Err(e)) => words.push(format!("súbor sa nedá prečítať: {e}")),
        _ => {}
    }
    (std, local, std_from, local_from, words)
}

/// The Czech names of the properties of CreaBIM's classes with no Slovak
/// name yet.
fn untranslated(t: &Tables, std: &Standard, local: &Local) -> Vec<String> {
    t.classes
        .iter()
        .flat_map(Class::all_prop_indexes)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|i| &std.vlastnosti[i].n)
        .filter(|n| !local.vlastnosti.contains_key(*n))
        .cloned()
        .collect()
}

/// The codes of CreaBIM's classes the standard has no template for.
fn missing_classes(t: &Tables) -> Vec<&'static str> {
    t.classes
        .iter()
        .filter(|c| {
            c.ifc.is_empty()
                && c.props.is_empty()
                && c.permit.is_empty()
                && c.build.is_empty()
                && c.operate.is_empty()
        })
        .map(|c| c.code)
        .collect()
}

fn load() -> Tables {
    let (std, local, std_from, local_from, words) = chosen();
    let mut t = build(&std, &local);
    let untranslated = untranslated(&t, &std, &local).len();
    let missing = missing_classes(&t);
    let mut s = format!(
        "DSS stiahnutý {} ({std_from}), preklad {} ({local_from})",
        std.stazeno, local.verzia
    );
    if untranslated > 0 {
        s.push_str(&format!(
            "; vlastnosti bez prekladu (po česky): {untranslated}"
        ));
    }
    if !missing.is_empty() {
        s.push_str(&format!("; triedy, ktoré DSS nemá: {}", missing.join(", ")));
    }
    for w in words {
        s.push_str("; ");
        s.push_str(&w);
    }
    t.source = s;
    t
}

/// The tables in use; replaced whole when a newer standard is taken
/// ([`install`]), the earlier ones kept, as what was read from them may
/// still be held.
static CURRENT: std::sync::RwLock<Option<&'static Tables>> = std::sync::RwLock::new(None);

fn tables() -> &'static Tables {
    if let Some(t) = *CURRENT.read().unwrap_or_else(|e| e.into_inner()) {
        return t;
    }
    let mut w = CURRENT.write().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = *w {
        return t;
    }
    let t: &'static Tables = Box::leak(Box::new(load()));
    *w = Some(t);
    t
}

/// Read the standard again (after a newer `dss.json` was put in the
/// folder).
pub fn reload() {
    let t: &'static Tables = Box::leak(Box::new(load()));
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(t);
}

/// What a downloaded standard would change, before it is taken.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preview {
    /// The day it was taken from comBIMe.
    pub edition: String,
    /// Newer than the one in use.
    pub newer: bool,
    /// Its properties, all of them.
    pub props: usize,
    /// CreaBIM's classes it has, of how many.
    pub classes_found: usize,
    pub classes_total: usize,
    /// CreaBIM's classes it has not.
    pub missing: Vec<String>,
    /// The properties of CreaBIM's classes with no Slovak name yet
    /// (shown in Czech).
    pub untranslated: Vec<String>,
    /// CreaBIM's classes whose properties asked for in a phase change.
    pub changed: Vec<String>,
}

fn read_standard(text: &str) -> Result<Standard, String> {
    let s: Standard = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("súbor nie je DSS v tvare dss.json: {e}"))?;
    if s.vlastnosti.is_empty() || s.skupiny.is_empty() || s.stazeno.trim().is_empty() {
        return Err("v súbore chýbajú vlastnosti, skupiny alebo dátum stiahnutia".into());
    }
    Ok(s)
}

/// What the standard `text` (a `dss.json`) would change.
pub fn preview(text: &str) -> Result<Preview, String> {
    let cand = read_standard(text)?;
    let (_, local, ..) = chosen();
    let new = build(&cand, &local);
    let now = tables();
    let names = |t: &Tables, l: &[usize]| -> std::collections::BTreeSet<&'static str> {
        l.iter()
            .filter_map(|i| t.props.get(*i))
            .map(|p| p.name)
            .collect()
    };
    let missing: Vec<String> = missing_classes(&new)
        .iter()
        .map(|c| c.to_string())
        .collect();
    let changed = new
        .classes
        .iter()
        .filter(|c| !missing.iter().any(|m| m == c.code))
        .filter(|c| {
            let Some(o) = now.classes.iter().find(|o| o.code == c.code) else {
                return true;
            };
            names(&new, &c.permit) != names(now, &o.permit)
                || names(&new, &c.build) != names(now, &o.build)
                || names(&new, &c.operate) != names(now, &o.operate)
        })
        .map(|c| c.title())
        .collect();
    Ok(Preview {
        edition: cand.stazeno.clone(),
        newer: cand.stazeno.as_str() > now.edition.as_str(),
        props: cand.vlastnosti.len(),
        classes_total: new.classes.len(),
        classes_found: new.classes.len() - missing.len(),
        untranslated: untranslated(&new, &cand, &local),
        missing,
        changed,
    })
}

/// Take the standard `text` (a `dss.json`): write it into the folder
/// (the one there before kept as `dss-predosly.json`) and read it.
pub fn install(text: &str) -> Result<std::path::PathBuf, String> {
    read_standard(text)?;
    let folder = dir().ok_or("nie je určený priečinok DSS pri programe")?;
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let path = folder.join(STANDARD_FILE);
    let tmp = folder.join("dss.json.novy");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    if path.is_file() {
        let _ = std::fs::copy(&path, folder.join("dss-predosly.json"));
    }
    std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))?;
    reload();
    Ok(path)
}

/// Where the standard in use comes from and how old it is, in words.
pub fn source() -> &'static str {
    &tables().source
}

/// The day the standard in use was taken from comBIMe ("2026-12-10").
pub fn edition() -> &'static str {
    &tables().edition
}

/// The name a property has now, for one it had before.
pub fn current_name(name: &str) -> &str {
    tables()
        .aliases
        .iter()
        .find(|(a, _)| *a == name)
        .map_or(name, |(_, b)| b)
}

/// Every class CreaBIM knows, in the standard's order.
pub fn classes() -> &'static [Class] {
    &tables().classes
}

/// The class with this code.
pub fn class(code: &str) -> Option<&'static Class> {
    let t = tables();
    let code = t
        .class_aliases
        .iter()
        .find(|(a, _)| *a == code)
        .map_or(code, |(_, b)| b);
    t.classes.iter().find(|c| c.code == code)
}

/// The property with this index.
pub fn prop(index: usize) -> Option<&'static Prop> {
    tables().props.get(index)
}

/// The property with this name.
pub fn prop_named(name: &str) -> Option<&'static Prop> {
    let t = tables();
    t.by_name.get(name).map(|i| &t.props[*i])
}

// ---------------------------------------------------------------------
// what is typed in

/// One element's (or system's, or the building's) class picked by hand
/// and the values typed in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// The class picked by hand: none takes the one it has by what it
    /// is; an empty code leaves it without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// The values typed in, by property name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<(String, String)>,
}

impl Entry {
    pub fn is_empty(&self) -> bool {
        self.class.is_none() && self.values.is_empty()
    }
    /// The value typed in for `name`, or under a name the property had
    /// before (a project typed in with an earlier standard).
    pub fn value(&self, name: &str) -> Option<&str> {
        self.values
            .iter()
            .find(|(n, _)| n == name)
            .or_else(|| self.values.iter().find(|(n, _)| current_name(n) == name))
            .map(|(_, v)| v.as_str())
    }
    pub fn set_value(&mut self, name: &str, value: &str) {
        let value = value.trim();
        self.values
            .retain(|(n, _)| n != name && current_name(n) != name);
        if !value.is_empty() {
            self.values.push((name.to_string(), value.to_string()));
        }
    }
}

/// Everything typed in for the standard (at most one per project).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DssData {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elements: Vec<(ElementId, Entry)>,
    /// By the code the system's pipes are drawn in ("SV").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub systems: Vec<(String, Entry)>,
    #[serde(default, skip_serializing_if = "Entry::is_empty")]
    pub building: Entry,
}

impl DssData {
    pub fn validate(&self) -> Result<(), String> {
        Ok(())
    }
    pub fn of(&self, id: ElementId) -> Option<&Entry> {
        self.elements.iter().find(|(e, _)| *e == id).map(|(_, v)| v)
    }
    pub fn of_mut(&mut self, id: ElementId) -> &mut Entry {
        if let Some(i) = self.elements.iter().position(|(e, _)| *e == id) {
            return &mut self.elements[i].1;
        }
        self.elements.push((id, Entry::default()));
        &mut self.elements.last_mut().unwrap().1
    }
    pub fn system(&self, code: &str) -> Option<&Entry> {
        self.systems.iter().find(|(c, _)| c == code).map(|(_, v)| v)
    }
    pub fn system_mut(&mut self, code: &str) -> &mut Entry {
        if let Some(i) = self.systems.iter().position(|(c, _)| c == code) {
            return &mut self.systems[i].1;
        }
        self.systems.push((code.to_string(), Entry::default()));
        &mut self.systems.last_mut().unwrap().1
    }
    fn tidy(&mut self, model: &Model) {
        self.elements
            .retain(|(id, e)| !e.is_empty() && model.get(*id).is_some());
        self.systems.retain(|(_, e)| !e.is_empty());
    }
}

/// The project's typed-in data (empty when there is none yet).
pub fn data(model: &Model) -> DssData {
    model
        .iter()
        .find_map(|e| match &e.kind {
            ElementKind::Dss(d) => Some(d.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// The edit that puts `new` in place of the project's typed-in data;
/// nothing when it is the same.
pub fn write(model: &Model, mut new: DssData, label: &str) -> Transaction {
    let tx = Transaction::new(label.to_string());
    new.tidy(model);
    let current = model.iter().find(|e| matches!(e.kind, ElementKind::Dss(_)));
    match current {
        Some(e) => {
            if let ElementKind::Dss(d) = &e.kind {
                if *d == new {
                    return tx;
                }
            }
            let mut after = e.clone();
            after.kind = ElementKind::Dss(new);
            tx.replace(e.clone(), after)
        }
        None if new == DssData::default() => tx,
        None => tx.insert(crate::Element::new(
            "Dátový štandard (DSS)",
            ElementKind::Dss(new),
        )),
    }
}

// ---------------------------------------------------------------------
// the class an element has by what it is

/// A pipe system's name in Slovak, by its code.
pub fn system_name(code: &str) -> String {
    match code {
        "SV" => "Studená voda",
        "TV" => "Teplá voda",
        "C" => "Cirkulácia teplej vody",
        "K" => "Splašková kanalizácia",
        "D" => "Dažďová kanalizácia",
        "PV" => "Požiarna voda – hydranty",
        "ZP" => "Plyn – zemný plyn",
        "UKP" => "Vykurovanie – prívod",
        "UKS" => "Vykurovanie – spiatočka",
        "CHP" => "Chladenie – prívod",
        "CHS" => "Chladenie – spiatočka",
        "O2" => "Kyslík O2",
        "AIR" => "Medicinálny vzduch AIR",
        "VAC" => "Vákuum VAC",
        "N2O" => "Oxid dusný N2O",
        "CO2" => "Oxid uhličitý CO2",
        "DYM" => "Dymovod – spaliny kotla",
        "VZP" => "VZT – prívod vzduchu",
        "VZO" => "VZT – odvod vzduchu",
        other => {
            return crate::mep::system(other).map_or(other.to_string(), |s| s.name.to_string())
        }
    }
    .to_string()
}

/// The class of a pipe system by its code.
pub fn system_class(code: &str) -> Option<&'static Class> {
    // the ducts outdoors: fresh air in and used air out
    match code {
        "VZC" => return class("JJ02"),
        "VZE" => return class("JJ03"),
        _ => {}
    }
    let kind = crate::mep::system(code).map(|s| s.kind)?;
    use crate::mep::SystemKind as K;
    let c = match kind {
        K::ColdWater => "JB01",
        K::HotWater => "JB02",
        K::Circulation => "JB03",
        K::Sanitary | K::Storm => "JD02",
        K::FireWater => "JB06",
        K::Gas => "JA01",
        K::HeatingSupply => "JG01",
        K::HeatingReturn => "JG02",
        K::CoolingSupply => "JF01",
        K::CoolingReturn => "JF02",
        K::Flue => "JE03",
        K::AirSupply => "JJ04",
        K::AirExhaust => "JJ05",
        // "medicinální plyn, vakuum, stlačený vzduch"
        K::MedGas => "HA00",
        // both ways in one run: neither the supply nor the return
        K::Refrigerant => "JF00",
        K::Other => return None,
    };
    class(c)
}

/// The class of a system, the hand-picked one first.
pub fn system_class_in(d: &DssData, code: &str) -> Option<&'static Class> {
    match d.system(code).and_then(|e| e.class.as_deref()) {
        Some(c) => class(c),
        None => system_class(code),
    }
}

fn by_ifc(entity: &str, predefined: &str) -> Option<&'static str> {
    let full = format!("{entity}{predefined}");
    classes()
        .iter()
        .filter(|c| c.group == Group::Component)
        .find(|c| c.ifc.eq_ignore_ascii_case(&full))
        .or_else(|| {
            classes()
                .iter()
                .filter(|c| c.group == Group::Component)
                .find(|c| c.ifc_entity().0.eq_ignore_ascii_case(entity))
        })
        .map(|c| c.code)
}

/// The class of a body by the IFC class it is given (a modelled part, a
/// free or an imported mesh). A plate, a proxy or a civil element says
/// nothing of what it is for: its class is picked by hand.
fn body_class(ifc: &str) -> Option<&'static str> {
    Some(match ifc {
        "IfcWall" | "IfcWallStandardCase" => "ULM001",
        "IfcSlab" => "ULK001",
        "IfcBeam" | "IfcMember" => "ULE001",
        "IfcColumn" => "ULD001",
        "IfcFooting" => "ULG004",
        "IfcPile" => "ULC006",
        "IfcRoof" => "NCE001",
        "IfcStair" | "IfcStairFlight" => "XSB001",
        "IfcRamp" | "IfcRampFlight" => "XSD001",
        "IfcRailing" => "FQD002",
        "IfcChimney" => "WPA002",
        "IfcCovering" => "NCB001",
        "IfcCurtainWall" => "NAA003",
        "IfcShadingDevice" => "RQD002",
        "IfcWindow" => "QQA002",
        "IfcDoor" => "QQC001",
        "IfcFurniture" => "CMB001",
        "IfcPlate" | "IfcBuildingElementProxy" | "IfcBuildingElementPart" | "IfcCivilElement" => {
            return None
        }
        other => return object_class(other, "", ""),
    })
}

pub(crate) fn object_class(class: &str, predefined: &str, key: &str) -> Option<&'static str> {
    let key = key.to_ascii_lowercase();
    Some(match (class, predefined) {
        ("IfcSanitaryTerminal", "WASHHANDBASIN") => "XKA003",
        ("IfcSanitaryTerminal", "TOILETPAN") | ("IfcSanitaryTerminal", "WCSEAT") => "XKB001",
        ("IfcSanitaryTerminal", "URINAL") => "XKC001",
        ("IfcSanitaryTerminal", _) => "XKA001",
        ("IfcWasteTerminal", _) => "XKE001",
        ("IfcFireSuppressionTerminal", "HOSEREEL" | "FIREHYDRANT") => "RNA006",
        ("IfcFireSuppressionTerminal", _) if key.contains("php") => "FMD002",
        ("IfcValve", "FAUCET") => "RNA003",
        // a medical gas zone valve box
        ("IfcValve", _) if key.contains("med-") => "RNB001",
        ("IfcValve", "GASCOCK") => "RNB001",
        ("IfcValve", "CHECK") => "RMA001",
        ("IfcValve", "REGULATING") | ("IfcValve", "PRESSUREREDUCING") => "RNA002",
        ("IfcValve", _) => "RNA001",
        ("IfcFurniture", "BED") => "UVB001",
        ("IfcFurniture", "CHAIR") => "UVA001",
        ("IfcFurniture", "TABLE") | ("IfcFurniture", "DESK") => "UBE001",
        ("IfcFurniture", "SOFA") => "CLC001",
        // cars and people give scale; they are not part of the building
        ("IfcFurniture", "NOTDEFINED")
            if key.contains("car") || key.contains("person") || key.contains("child") =>
        {
            return None
        }
        ("IfcFurniture", _) => "CMB001",
        // household appliances, by the examples the standard gives for
        // its classes (George 2026-11-22); a washing machine has none
        ("IfcElectricAppliance", "FRIDGE_FREEZER" | "REFRIGERATOR" | "FREEZER") => "ECC000",
        ("IfcElectricAppliance", "ELECTRICCOOKER") => "EBH000",
        ("IfcElectricAppliance", "DISHWASHER") => "HKA000",
        ("IfcElectricAppliance", "TUMBLEDRYER") => "HPA001",
        ("IfcElectricAppliance", _) => return None,
        ("IfcAudioVisualAppliance", _) => "PZB000",
        ("IfcSwitchingDevice", _) => "SJA002",
        // a fan-coil heats and cools water-fed with a fan; a manifold
        // splits and gathers the heating water
        (_, _) if crate::fixture::is_cooling(&key) => "EPD000",
        (_, _) if crate::fixture::is_manifold(&key) => "XZA001",
        ("IfcElectricDistributionBoard", _) => "XDC002",
        // the main earthing terminal: where the protective bonding
        // conductors (PB) meet
        ("IfcCableFitting", _) if key.contains("main-earthing-terminal") => "XEB000",
        // a pole of an overhead line on the plot: "stožár"
        ("IfcColumn", _) if key.contains("pole") => "UBD001",
        ("IfcColumn", _) => "ULD001",
        ("IfcOutlet", _) => "XDB001",
        ("IfcSensor", "SMOKESENSOR") => "BQF002",
        ("IfcLightFixture", "SECURITYLIGHTING") => "EAA002",
        ("IfcLightFixture", _) => "EAA001",
        // a gas boiler (the catalogue's are condensing gas boilers)
        ("IfcBoiler", _) if key.contains("elektr") => "EBA003",
        ("IfcBoiler", _) => "EMB002",
        ("IfcFan", "PROPELLORAXIAL") => "GQB002",
        ("IfcFan", _) => "GQB001",
        ("IfcSpaceHeater", "RADIATOR") => "EPC001",
        ("IfcTank", _) if key.contains("zasobnik") => "CPA001",
        ("IfcTank", _) if key.contains("retention") => "CMA005",
        ("IfcTank", _) if key.contains("soakaway") => "CMA008",
        // a cesspit: a closed tank at atmospheric pressure ("nádrž
        // kanalizace, jímky a poklopy")
        ("IfcTank", _) if key.contains("cesspit") => "CMA002",
        ("IfcTank", _) => "CMB003",
        // a pumping shaft
        ("IfcDistributionChamberElement", "SUMP") if key.contains("pumping") => "GPA006",
        ("IfcDistributionChamberElement", "SUMP") => "CMA008",
        ("IfcDistributionChamberElement", _) => "XMC001",
        ("IfcUnitaryEquipment", _) if key.contains("heat-tc") => "EGA002",
        ("IfcUnitaryEquipment", "SPLITSYSTEM") => "EQD001",
        // a ventilation unit with heat recovery, central or of one room
        ("IfcUnitaryEquipment", "AIRHANDLER") => "GQB010",
        // any other unit: nothing says what it does
        ("IfcUnitaryEquipment", _) => return None,
        // the distribution box of a radial duct system
        ("IfcDuctFitting", "JUNCTION") => "XZA001",
        ("IfcFlowMeter", "GASMETER") => "BFA006",
        ("IfcFlowMeter", "WATERMETER") => "BFA002",
        // a scanner, a ventilator, a steriliser: the standard has no
        // class for them (XZA003 is a device of medical gases)
        ("IfcMedicalDevice", _) if key.contains("hosp-") => return None,
        ("IfcMedicalDevice", _) => "XZA003",
        _ => return by_ifc(class, predefined),
    })
}

/// The class of a valve or accessory by its kind's code; `gas`: on a pipe
/// of gas or medical gas; `name`: its own name, a fan's telling its type.
fn valve_class(code: &str, gas: bool, name: &str) -> Option<&'static str> {
    Some(match code {
        // a valve box of medical gases, a ball valve on a gas pipe
        "krabica" => "RNB001",
        "uzaver" if gas => "RNB001",
        "uzaver" | "rohovy" | "spiatocka" => "RNA001",
        "spatna" => "RMA001",
        "filter" | "filterVzt" => "HQB003",
        "redukcny" | "vyvazovaci" | "termostaticky" => "RNA002",
        "rtd" => "KHA001",
        "vodomer" => "BFA002",
        "kohut" => "RNB001",
        "hup" => "RNB004",
        "plynomer" => "BFA006",
        "regulator" => "RNB010",
        "tap" => "RNB011",
        "spotrebic" => "EMA004",
        "cistiaci" => "XMA012",
        "vpust" => "XKE001",
        "hydrant" => "RNA006",
        "vyustP" | "vyustO" => "RNB008",
        "klapkaReg" => "RNB006",
        "klapkaPoz" => "FMA001",
        "tlmic" => "RQC002",
        // S&P's MIXVENT-TD, the in-line fans the extraction places, are
        // mixed-flow (diagonal) ones
        "ventilator" if name.contains("TD-") => "GQB003",
        "ventilator" => "GQB001",
        "vyvod" => "XZA003",
        "cerpadlo" => "GPB002",
        "odvzdusnenie" => "FLA003",
        "vypustenie" => "RNA003",
        "privzdus" => "FLC001",
        "chranicka" => "FNB002",
        "ppUtesnenie" => "FMG001",
        "lapac" => "HQB004",
        // a condensate funnel with its trap: "sifon"
        "kondenzat" => "RMD001",
        // a soil stack's cap: "střešní hlavice"
        "hlavica" => "RND003",
        "vyfukVzt" => "RND013",
        _ => return None,
    })
}

/// The class of a room of type `rt`: first what its name (and use) says
/// more closely than the type does, by the examples the standard gives.
/// `above`: its storey is over the ground floor.
fn room_class(
    rt: crate::roomtype::RoomType,
    name: &str,
    occupancy: &str,
    above: bool,
) -> Option<&'static str> {
    use crate::roomtype::RoomType as R;
    let name = name.trim().to_lowercase();
    let both = format!("{name} {}", occupancy.to_lowercase());
    let has = |words: &[&str]| words.iter().any(|w| both.contains(w));
    let named = |words: &[&str]| words.iter().any(|w| name.contains(w));
    let starts = |words: &[&str]| words.iter().any(|w| name.starts_with(w));
    const BALCONY: [&str; 6] = ["balk", "lodž", "lodz", "loggi", "logia", "strešná teras"];
    const TERRACE: [&str; 2] = ["teras", "terrace"];
    // outdoors, whatever room it belongs to ("Terasa pri obývacej izbe")
    if starts(&BALCONY) || rt == R::Other && has(&BALCONY) {
        return Some("AAB02");
    }
    if starts(&TERRACE) || rt == R::Other && has(&TERRACE) {
        return Some(if above { "AAB02" } else { "AAD01" });
    }
    if named(&["upratov"]) {
        return Some("CBB01");
    }
    let accessible = has(&["bezbar", "imobil", "accessible"]);
    Some(match rt {
        R::Bathroom if accessible => "ABA02",
        R::Toilet if accessible => "ABB02",
        R::Bathroom if named(&["sprch", "shower"]) && !named(&["kúpeľ", "kupel", "koupel"]) => {
            "ABE01"
        }
        R::Bathroom => "ABA01",
        R::Toilet => "ABB01",
        // "Izba" is a room to live and sleep in, "Obývacia izba" the
        // living space
        R::Living
            if named(&["izba", "pokoj"]) && !has(&["obýv", "obyv", "living", "denn", "spoloč"]) =>
        {
            "AAA01"
        }
        R::Living => "AAB01",
        R::Bedroom | R::Children => "AAA01",
        R::Dining => "BEA01",
        R::Kitchen => "BBA02",
        // "vestibul: zádveří, závětří, vchod, vstupní hala"
        R::Hall if named(&["zádver", "zadver", "závetr", "vstup", "entrance", "lobby"]) => {
            "EAA01"
        }
        R::Hall => "EAC01",
        R::Staircase => "EAD01",
        R::Wardrobe => "ABD01",
        // "sklad potravin: spíž"; "sklad vybavení: komora"
        R::Pantry if named(&["špajz", "spajz", "spíž", "spiz", "potrav", "pantry"]) => "CAG01",
        R::Pantry if named(&["odpad"]) => "CAA01",
        R::Pantry if named(&["komor", "sklad", "store"]) => "CBA01",
        R::Pantry => "CAG01",
        R::Laundry => "BAG01",
        // "společný instalační prostor: technická místnost, kotelna"; a
        // lift's machine room is of machinery alone
        R::Utility if has(&["výťah", "vytah"]) => "DAC01",
        R::Utility => "DAD01",
        R::Garage => "CBD01",
        R::Office if named(&["zasad", "meeting"]) => "BAB01",
        R::Office if named(&["učeb", "class"]) => "BAE01",
        R::Office => "BAA01",
        R::Ward if named(&["lôžk"]) => "AAA01",
        R::Ward if named(&["ordin"]) => "BAJ06",
        R::Ward => "BAH01",
        R::Other => {
            const MORE: [(&[&str], &str); 17] = [
                (&["čakár", "cakar", "waiting"], "AAC01"),
                (&["dvor", "átri", "atri", "courtyard"], "AAD01"),
                (&["saun"], "ABF01"),
                (&["recepc", "reception"], "BAC01"),
                (&["dieln", "dielň", "workshop"], "BBB01"),
                (&["predajň", "predajn", "obchod", "shop"], "BAD01"),
                (&["knižn", "študov", "library"], "BAF01"),
                (&["bazén", "telocvič", "swimming"], "BDA01"),
                (&["posilň", "cvičeb", "fitn", "gym"], "BDB01"),
                (&["odpad", "waste"], "CAA01"),
                (&["archív", "archiv"], "CAD01"),
                (&["pivnic", "povala", "podkrov", "cellar", "attic"], "CBA01"),
                (&["bicyk", "kočik"], "CBD01"),
                (&["server"], "DAB01"),
                (&["výťah", "vytah", "lift"], "EAE01"),
                (&["šacht", "sacht", "shaft"], "EBB01"),
                (&["pasáž", "prejazd", "podjazd"], "EAF01"),
            ];
            return MORE.iter().find(|(w, _)| has(w)).map(|(_, c)| *c);
        }
    })
}

/// Whether a door's leaves slide (one that opens at least, none turning).
fn slides(o: &crate::Opening) -> bool {
    if o.sliding().is_some() {
        return true;
    }
    let (fields, _) = crate::joinery::division_of(o).layout_of(
        true,
        o.width,
        o.height,
        crate::joinery::frame_width(o),
    );
    let mut opens = fields
        .iter()
        .map(|f| f.sash.op)
        .filter(|op| *op != crate::LeafOp::Fixed)
        .peekable();
    opens.peek().is_some() && opens.all(|op| op.slides_left().is_some())
}

/// The class of a beam or column that is a member of a timber roof or a
/// steel frame, by what it does there: what pushes is a column, what
/// pulls a tie, the rest beams (the standard's own examples: "věnec,
/// pozednice, vaznice, krokev, příhradový vazník").
fn role_class(r: crate::framing::Role) -> &'static str {
    use crate::framing::Role as R;
    match r {
        R::Post | R::SteelColumn | R::Strut | R::KneeBrace => "ULD001",
        R::Collar | R::TieRod => "ULF001",
        // "zavětrování"
        R::BracingRod => "UML001",
        R::Rafter
        | R::Purlin
        | R::RidgePurlin
        | R::WallPlate
        | R::TieBeam
        | R::Trimmer
        | R::ValleyRafter
        | R::HipRafter
        | R::Sprocket
        | R::SteelBeam
        | R::Truss
        | R::Joist => "ULE001",
    }
}

/// Whether a material insulates: its design conductivity, or its name
/// where it gives none.
fn insulates(model: &Model, id: Option<ElementId>) -> bool {
    let Some((e, m)) = id.and_then(|id| model.get(id)).and_then(|e| match &e.kind {
        ElementKind::Material(m) => Some((e, m)),
        _ => None,
    }) else {
        return false;
    };
    match m.lambda.filter(|l| *l > 0.0) {
        Some(l) => l <= INSULATING,
        None => {
            let n = e.name.to_lowercase();
            ["xps", "eps", "insulation", "tepelná izol", "minerálna vlna"]
                .iter()
                .any(|w| n.contains(w))
        }
    }
}

/// The greatest λ of a thermal insulation, W/(m·K): EN ISO 9229 has a
/// material under 0,065 as one.
const INSULATING: f64 = 0.065;

/// A board of insulation or render round a beam or a column.
fn wrap_class(p: &crate::wrap::WrapPiece) -> &'static str {
    if p.plaster {
        "FSA001"
    } else {
        "RQA002"
    }
}

/// The class an element has by what it is, if the standard has one for
/// it.
pub fn auto_class(model: &Model, e: &crate::Element) -> Option<&'static Class> {
    let code = match &e.kind {
        // "průsvitná stěna: stěna – sklo, výkladec"
        ElementKind::Wall(w) if w.curtain.is_some() => Some("NAA003"),
        ElementKind::Wall(w) => {
            let rules = crate::masonry::rules(model);
            Some(if crate::masonry::is_bearing(model, w, &rules) {
                "ULM001"
            } else {
                "NAB003"
            })
        }
        // a suspended ceiling's build-up drawn as a slab is a ceiling
        ElementKind::Slab(_)
            if crate::assembly::assembly_of(model, e)
                .is_some_and(|(a, _)| a.name.starts_with("Podhľad")) =>
        {
            Some("NCD002")
        }
        // a base slab between strip footings: DSS "podkladní vrstva"
        // (IfcSlab BASESLAB, "podkladní beton"); a foundation slab
        // carrying the building on its own stays "nosná deska" (George
        // 2026-11-27)
        ElementKind::Slab(s) if crate::slab::kind_of(model, s) == crate::SlabKind::Base => {
            Some("UMC002")
        }
        ElementKind::Slab(_) => Some("ULK001"),
        ElementKind::Opening(o) => match o.kind {
            crate::OpeningKind::Door if o.garage.is_some() => Some("QQE001"),
            crate::OpeningKind::Door if slides(o) => Some("QQC003"),
            crate::OpeningKind::Door => Some("QQC001"),
            crate::OpeningKind::Window => {
                let in_roof = model
                    .get(o.host)
                    .is_some_and(|h| matches!(h.kind, ElementKind::Roof(_)));
                Some(if in_roof {
                    "QQA003"
                } else if o.sill < 0.05 && o.height >= 1.9 {
                    "QQB002"
                } else {
                    "QQA002"
                })
            }
            crate::OpeningKind::Hole if o.is_penetration() => Some("XTA003"),
            crate::OpeningKind::Hole => Some("XTA001"),
            // the standard's example of its "šachta" (IfcOpeningElement
            // RECESS) is a niche: "výklenek"
            crate::OpeningKind::Niche => Some("XTB001"),
        },
        // a roof window is a window (DSS "okno – vnější"), the IFC export
        // giving it the predefined type SKYLIGHT; a rooflight on a kerb is
        // a "světlík" (střešní světlík, IfcWindow LIGHTDOME)
        ElementKind::RoofWindow(w) if w.on_kerb() => Some("QQA003"),
        // a sun tunnel: "světlovod"
        ElementKind::RoofWindow(w) if w.is_tunnel() => Some("QQA004"),
        ElementKind::RoofWindow(_) => Some("QQA002"),
        ElementKind::Shaft(_) => Some("XTB001"),
        ElementKind::Column(c) => Some(match (&c.piece, &c.framing) {
            (Some(p), _) => wrap_class(p),
            // a board of insulation drawn as a column
            (_, None) if insulates(model, c.material) => "RQA002",
            _ => "ULD001",
        }),
        ElementKind::Beam(b) => Some(match (&b.piece, &b.framing) {
            (Some(p), _) => wrap_class(p),
            (_, Some(f)) => role_class(f.role),
            (_, None) if insulates(model, b.material) => "RQA002",
            _ => "ULE001",
        }),
        ElementKind::Roof(r) => Some(match r.effective_shape() {
            crate::RoofShape::Flat => "NCE003",
            _ => "NCE004",
        }),
        ElementKind::Stair(s) if s.ramp.is_some() => Some("XSD001"),
        ElementKind::Stair(_) => Some("XSB001"),
        ElementKind::Lift(_) => Some("GMB001"),
        ElementKind::Escalator(x) => Some(if x.walkway { "GLA001" } else { "GLE001" }),
        ElementKind::RetainingWall(_) => Some("ULL001"),
        ElementKind::Fence(_) => Some("RUA002"),
        // only a handrail on a wall
        ElementKind::Railing(r) if r.wall.is_some() => Some("FQC002"),
        ElementKind::Railing(_) => Some("FQD002"),
        ElementKind::Footing(f) => match f.kind {
            crate::FootingKind::Strip => Some("ULC011"),
            crate::FootingKind::Pad => Some("ULG004"),
            crate::FootingKind::Pile => Some("ULC006"),
        },
        // tiles in a grid, or one whole surface
        ElementKind::Ceiling(c) => Some(if c.grid > 0.0 { "NCD003" } else { "NCD002" }),
        ElementKind::Soffit(_) => Some("NCD001"),
        // roof flashing: gutters, downpipes, outlets and the rest
        ElementKind::Flashing(f) => Some(match &f.item {
            crate::flashing::FlashingItem::Gutter(_) => "WMB001",
            crate::flashing::FlashingItem::Downpipe(d)
                if d.profile == crate::flashing::DownpipeProfile::Square =>
            {
                "WPB001"
            }
            crate::flashing::FlashingItem::Downpipe(_) => "WPA001",
            crate::flashing::FlashingItem::Outlet(_) => "XKE001",
            _ => "NED002",
        }),
        ElementKind::Room(r) => room_class(
            crate::roomtype::RoomType::of(&r.occupancy, &e.name),
            &e.name,
            &r.occupancy,
            crate::members::elevation(model, r.level) > 1.0,
        ),
        ElementKind::Site(s) => match &s.form {
            crate::SiteForm::Plant { form, .. } => Some(match form {
                crate::site::PlantForm::Shrub => "TRA001",
                _ => "TRA002",
            }),
            // a lawn, or the paved surface with its courses
            crate::SiteForm::Area { .. } => {
                let n = e.name.to_lowercase();
                let lawn = ["trávn", "travn", "lawn", "grass"];
                Some(if lawn.iter().any(|w| n.contains(w)) {
                    "NCG002"
                } else {
                    "NCA001"
                })
            }
            // a pit dug, or the ground levelled ("srovnaný terén")
            crate::SiteForm::Earthwork { .. } => Some("UTB001"),
            crate::SiteForm::Terrain { .. } | crate::SiteForm::Building { .. } => None,
        },
        ElementKind::Pipe(p) => Some(if p.kind().is_air() && p.height_mm.is_some() {
            "WPB001"
        } else {
            "WPA001"
        }),
        ElementKind::Valve(v) => {
            use crate::mep::SystemKind as K;
            let gas = v
                .host(model)
                .is_some_and(|p| matches!(p.kind(), K::Gas | K::MedGas));
            valve_class(&v.kind, gas, &e.name)
        }
        ElementKind::Circuit(_) => Some("JK01"),
        // a cooker with gas burners is a gas appliance
        ElementKind::Object(_)
            if crate::objects::type_of(model, e).is_some_and(|t| {
                t.ifc.predefined == "ELECTRICCOOKER"
                    && crate::objects::Supply::of(t).is_some_and(|s| s.gas_kw.is_some())
            }) =>
        {
            Some("EMA004")
        }
        // fire equipment (George 2026-12-15): a portable extinguisher, an
        // inner hydrant (a hose reel or a wall hydrant)
        ElementKind::Object(_)
            if crate::objects::type_of(model, e).is_some_and(|t| t.fire.is_some()) =>
        {
            crate::objects::type_of(model, e)
                .and_then(|t| t.fire.as_ref())
                .map(|f| if f.is_hose() { "RNA006" } else { "FMD002" })
        }
        ElementKind::Object(_) => crate::objects::type_of(model, e).and_then(|t| {
            object_class(
                &t.ifc.class,
                &t.ifc.predefined,
                t.catalogue.as_deref().unwrap_or(""),
            )
        }),
        ElementKind::Part(p) if !p.void => body_class(&p.ifc_class),
        ElementKind::FreeMesh(m) => body_class(&m.ifc_class),
        _ => None,
    };
    code.and_then(class)
}

/// An element's class: the one picked by hand, else its own by what it
/// is.
pub fn class_in(model: &Model, d: &DssData, e: &crate::Element) -> Option<&'static Class> {
    match d.of(e.id).and_then(|x| x.class.as_deref()) {
        Some(code) => class(code),
        None => auto_class(model, e),
    }
}

/// An element's class (looks the typed-in data up; for many elements
/// read [`data`] once and use [`class_in`]).
pub fn class_of(model: &Model, e: &crate::Element) -> Option<&'static Class> {
    class_in(model, &data(model), e)
}

/// The building's class: picked by hand, else by the kind of building the
/// project information names ("1112 – …", the classification of decree
/// 59/2025), else a one-dwelling house. A kind with no class here is
/// left without one, never taken for a house.
pub fn building_class(model: &Model, d: &DssData) -> Option<&'static Class> {
    if let Some(c) = d.building.class.as_deref() {
        return class(c);
    }
    let kind = model
        .project_info()
        .map(|(_, p)| p.building_kind.trim().to_string())
        .unwrap_or_default();
    if kind.is_empty() {
        return class("AA01");
    }
    class(match crate::project::kind_code(&kind) {
        "1111" => "AA01",
        "1112" => "AB01",
        "1113" | "1120" => "AC00",
        "1211" => "AD03",
        "1220" => "CA00",
        "1230" => "CD00",
        "1250" => "DB00",
        "1260" => "BA00",
        "1311" | "1312" | "1313" => "NC01",
        _ => return None,
    })
}

// ---------------------------------------------------------------------
// values

/// A value of a property.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A number in the property's first unit.
    Num(f64),
    Int(i64),
    Text(String),
    Bool(bool),
}

impl Value {
    pub fn shown(&self, prop: &Prop) -> String {
        match self {
            Value::Num(v) => {
                let s = if (v.fract()).abs() < 1e-9 {
                    format!("{v:.0}")
                } else if v.abs() >= 100.0 {
                    format!("{v:.1}")
                } else {
                    format!("{v:.3}")
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_string()
                };
                match prop.unit() {
                    "" => s,
                    u => format!("{s} {u}"),
                }
            }
            Value::Int(v) => v.to_string(),
            Value::Text(t) => t.clone(),
            Value::Bool(true) => "áno".into(),
            Value::Bool(false) => "nie".into(),
        }
    }

    /// A typed-in text as a value of `prop`; none when it doesn't read
    /// as one.
    pub fn parse(prop: &Prop, text: &str) -> Option<Value> {
        let t = text.trim();
        if t.is_empty() {
            return None;
        }
        match prop.kind {
            PropKind::Number => {
                let num: String = t
                    .replace(',', ".")
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
                    .collect();
                num.parse().ok().map(Value::Num)
            }
            PropKind::Integer => t.parse().ok().map(Value::Int),
            PropKind::Bool => match t.to_lowercase().as_str() {
                "áno" | "ano" | "a" | "1" | "true" | "yes" => Some(Value::Bool(true)),
                "nie" | "ne" | "n" | "0" | "false" | "no" => Some(Value::Bool(false)),
                _ => None,
            },
            PropKind::Text | PropKind::Date => Some(Value::Text(t.to_string())),
        }
    }
}

/// Where a value came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Measured on the model or taken from it.
    Model,
    /// A calculation's result.
    Calc,
    /// Typed in.
    Typed,
    /// Not asked of this element (a fixed pane has no active leaf, a
    /// window or door that is no fire closure no fire rating): the value
    /// is the reason, and the IFC file leaves it out.
    NotApplicable,
}

/// A length in metres in a property's first unit.
fn length_in(prop: &Prop, metres: f64) -> f64 {
    match prop.unit() {
        "mm" => metres * 1000.0,
        "cm" => metres * 100.0,
        "km" => metres / 1000.0,
        _ => metres,
    }
}

fn area_in(prop: &Prop, m2: f64) -> f64 {
    match prop.unit() {
        "cm²" => m2 * 1e4,
        "mm²" => m2 * 1e6,
        "km²" => m2 / 1e6,
        _ => m2,
    }
}

fn volume_in(prop: &Prop, m3: f64) -> f64 {
    match prop.unit() {
        "cm³" => m3 * 1e6,
        "l" => m3 * 1000.0,
        _ => m3,
    }
}

/// A pipe type's permissible operating pressure, bar, and its stage as
/// the maker states it: the pipe types are the services' data, which
/// register this once.
pub type PipePressure = fn(&str, f64, crate::mep::SystemKind) -> Option<(f64, Option<String>)>;

static PIPE_PRESSURE: OnceLock<PipePressure> = OnceLock::new();

/// Register the pipes' pressures; the first call wins.
pub fn set_pipe_pressure(f: PipePressure) {
    let _ = PIPE_PRESSURE.set(f);
}

/// What the model knows of an element, by property name: (name, value in
/// SI or as text, what it is).
enum Known {
    Len(f64),
    Area(f64),
    Vol(f64),
    /// Already in the property's unit.
    Raw(f64),
    Text(String),
    Bool(bool),
    /// Not asked of it, for this reason.
    NotApplicable(&'static str),
}

fn put(out: &mut Vec<(&'static str, Known, Source)>, name: &'static str, k: Known) {
    if !out.iter().any(|(n, _, _)| *n == name) {
        out.push((name, k, Source::Model));
    }
}

fn level_name(model: &Model, id: Option<ElementId>) -> Option<String> {
    id.and_then(|l| model.get(l)).map(|l| l.name.clone())
}

fn level_of_element(e: &crate::Element) -> Option<ElementId> {
    match &e.kind {
        ElementKind::Wall(w) => Some(w.level),
        ElementKind::Slab(s) => Some(s.level),
        ElementKind::Room(r) => Some(r.level),
        ElementKind::Ceiling(c) => Some(c.level),
        ElementKind::Object(o) => Some(o.level),
        k => crate::members::level_of(k),
    }
}

/// What is worked out once for the whole model: the take-off's
/// measures, the marks, the typed-in data and the project's phases.
pub struct Ctx {
    /// The take-off by element, measured when first asked for: most of
    /// the time of a selection went into it, also for an element no class
    /// of the standard describes.
    lines: std::sync::OnceLock<std::collections::HashMap<ElementId, Vec<crate::takeoff::Line>>>,
    marks: std::collections::HashMap<ElementId, String>,
    /// What each earthwork digs out, m³.
    dug: std::collections::HashMap<ElementId, f64>,
    pub data: DssData,
    pub phases: Vec<Phase>,
}

impl Ctx {
    pub fn new(model: &Model) -> Self {
        Self {
            lines: Default::default(),
            marks: crate::marks(model),
            dug: if model.iter().any(|e| {
                matches!(&e.kind, ElementKind::Site(s) if matches!(s.form, crate::SiteForm::Earthwork { .. }))
            }) {
                let (_, taken) = crate::earthworks::schedule(model);
                taken.iter().map(|t| (t.id, t.cut + t.topsoil)).collect()
            } else {
                Default::default()
            },
            data: data(model),
            phases: project_phases(model),
        }
    }

    /// The lines of the take-off of `id`; `model` is the one it was made of.
    fn lines(&self, model: &Model, id: ElementId) -> &[crate::takeoff::Line] {
        self.lines
            .get_or_init(|| {
                let mut lines: std::collections::HashMap<_, Vec<_>> = Default::default();
                for l in crate::takeoff::lines(model) {
                    lines.entry(l.element).or_default().push(l);
                }
                lines
            })
            .get(&id)
            .map_or(&[][..], |v| v.as_slice())
    }
}

/// The values the model and the calculations give an element, before
/// anything typed in.
fn known(model: &Model, cx: &Ctx, e: &crate::Element) -> Vec<(&'static str, Known, Source)> {
    let mut out = Vec::new();
    // measured as the take-off measures it
    // (a base slab's KARI mesh is a line of its own, not the slab's)
    let lines: Vec<&crate::takeoff::Line> = cx
        .lines(model, e.id)
        .iter()
        .filter(|l| l.category != "Reinforcement")
        // a fence's are its bill of materials: its rails and boards run
        // longer than it does
        .filter(|_| !matches!(e.kind, ElementKind::Fence(_)))
        // a WC's pre-wall is an item of its own ([`prewall`])
        .filter(|l| l.category != "Pre-walls")
        .collect();
    if !lines.is_empty() {
        let vol: f64 = lines.iter().map(|l| l.quantity.volume).sum();
        let area = lines.iter().map(|l| l.quantity.area).fold(0.0, f64::max);
        let len = lines.iter().map(|l| l.quantity.length).fold(0.0, f64::max);
        let thick: f64 = lines.iter().map(|l| l.thickness).sum();
        if vol > 0.0 {
            put(&mut out, "objem", Known::Vol(vol));
        }
        if area > 0.0 {
            put(&mut out, "plocha", Known::Area(area));
        }
        if len > 0.0 {
            put(&mut out, "dĺžka", Known::Len(len));
        }
        if thick > 0.0 && !matches!(e.kind, ElementKind::Opening(_) | ElementKind::Object(_)) {
            put(&mut out, "hrúbka", Known::Len(thick));
        }
    }
    if let Some(l) = level_name(model, level_of_element(e)) {
        put(&mut out, "podlažie", Known::Text(l));
    }
    match &e.kind {
        ElementKind::Wall(w) => {
            put(&mut out, "výška", Known::Len(w.height));
            put(&mut out, "hrúbka", Known::Len(w.thickness));
            put(&mut out, "dĺžka", Known::Len(w.length()));
        }
        ElementKind::Slab(s) => {
            put(&mut out, "hrúbka", Known::Len(s.thickness));
            // a base slab's welded mesh (UMC002 "typ siete")
            if let Some(m) = s
                .reinforcement
                .as_ref()
                .and_then(|r| crate::kari::mesh(&r.mesh))
            {
                put(
                    &mut out,
                    "typ siete",
                    Known::Text(format!("KARI {}", m.designation())),
                );
            }
            let mut per = 0.0;
            for i in 0..s.boundary.len() {
                per += (s.boundary[(i + 1) % s.boundary.len()] - s.boundary[i]).length();
            }
            if per > 0.0 {
                put(&mut out, "obvod", Known::Len(per));
            }
        }
        ElementKind::Opening(o) => {
            put(&mut out, "šírka", Known::Len(o.width));
            put(&mut out, "výška", Known::Len(o.height));
            if o.kind == crate::OpeningKind::Window {
                put(
                    &mut out,
                    "výška parapetu",
                    Known::Len(o.sill_from_floor(model)),
                );
            }
            if o.is_joinery() {
                joinery_values(&mut out, o);
            }
        }
        // a roof window: its frame's size, how it opens and its glazing's
        // values from the maker's data sheet
        // a sun tunnel: its frame, its tube's diameter and length, its
        // U and light transmission from the maker's EPD
        ElementKind::RoofWindow(w) if w.is_tunnel() => {
            put(&mut out, "šírka", Known::Len(w.width));
            put(&mut out, "výška", Known::Len(w.length));
            if let Some(d) = w.size().and_then(|z| z.tube) {
                put(&mut out, "priemer", Known::Len(d / 1000.0));
            }
            if let Some(l) = crate::roofwindow::tube(model, w).and_then(|t| t.length()) {
                put(&mut out, "dĺžka", Known::Len(l));
            }
            if let Some(g) = w.glazing() {
                if let Some(u) = g.urc {
                    put(
                        &mut out,
                        "súčiniteľ prechodu tepla – navrhnutý",
                        Known::Raw(u),
                    );
                }
                if let Some(t) = g.tv {
                    put(&mut out, "svetelný činiteľ prestupu", Known::Raw(t));
                }
                if let Some(r) = g.rw {
                    put(&mut out, "vážená nepriezvučnosť", Known::Raw(r));
                }
                if !g.words.is_empty() {
                    put(&mut out, "typ zasklenia", Known::Text(g.words.clone()));
                }
            }
        }
        ElementKind::RoofWindow(w) => {
            put(&mut out, "šírka", Known::Len(w.width));
            put(&mut out, "výška", Known::Len(w.length));
            put(&mut out, "počet krídel", Known::Raw(1.0));
            if let Some(s) = w.series() {
                put(
                    &mut out,
                    "typ otvárania",
                    Known::Text(
                        match s.opening {
                            crate::roofwindow::Opening::Pivot => "kyvné",
                            crate::roofwindow::Opening::TopHungPivot => "výklopno-kyvné",
                            crate::roofwindow::Opening::Fixed => "neotváravé",
                            crate::roofwindow::Opening::Rod => "otváravé ovládacou tyčou",
                            crate::roofwindow::Opening::Electric => "otváravé elektricky",
                        }
                        .into(),
                    ),
                );
            }
            if w.series()
                .is_some_and(|s| s.opening != crate::roofwindow::Opening::Fixed)
            {
                put(&mut out, "šírka aktívneho krídla", Known::Len(w.width));
            }
            let p = w.performance();
            if let Some(u) = p.uw {
                put(
                    &mut out,
                    "súčiniteľ prechodu tepla – navrhnutý",
                    Known::Raw(u),
                );
            }
            if let Some(g) = p.g {
                put(&mut out, "solárny faktor", Known::Raw(g));
            }
            if let Some(t) = p.tv {
                put(&mut out, "svetelný činiteľ prestupu", Known::Raw(t));
            }
            if let Some(r) = p.rw {
                put(&mut out, "vážená nepriezvučnosť", Known::Raw(r));
            }
            for name in FIRE_CLOSURE {
                put(
                    &mut out,
                    name,
                    Known::NotApplicable("okno nie je požiarny uzáver"),
                );
            }
        }
        ElementKind::Room(r) => {
            put(&mut out, "názov miestnosti", Known::Text(e.name.clone()));
            let area = crate::room::area(model, e.id);
            if area > 0.0 {
                put(&mut out, "plocha", Known::Area(area));
            }
            let h = crate::room::height(model, r);
            if h > 0.0 {
                put(&mut out, "svetlá výška", Known::Len(h));
                put(&mut out, "výška", Known::Len(h));
                if area > 0.0 {
                    put(&mut out, "objem", Known::Vol(area * h));
                }
            }
            if !r.fire_zone.is_empty() {
                put(&mut out, "požiarny úsek", Known::Text(r.fire_zone.clone()));
            }
            if !r.number.is_empty() {
                put(&mut out, "označenie", Known::Text(r.number.clone()));
            }
        }
        ElementKind::Pipe(p) => {
            put(&mut out, "dĺžka", Known::Len(p.length()));
            put(&mut out, "označenie systému", Known::Text(p.system.clone()));
            if let Some(s) = p.system_def() {
                put(&mut out, "typ média", Known::Text(system_name(s.code)));
                put(&mut out, "druh systému", Known::Text(system_name(s.code)));
            }
            if !p.pipe_type.is_empty() {
                put(&mut out, "druh rúry", Known::Text(p.pipe_type.clone()));
            }
            match p.height_mm {
                Some(h) => {
                    put(
                        &mut out,
                        "rozmery prierezu",
                        Known::Text(format!("{:.0} × {:.0}", p.outer_mm, h)),
                    );
                    put(&mut out, "šírka", Known::Len(p.outer_mm / 1000.0));
                    put(&mut out, "výška", Known::Len(h / 1000.0));
                    put(
                        &mut out,
                        "plocha prierezu",
                        Known::Area(p.outer_mm * h / 1e6),
                    );
                }
                None => {
                    if p.nominal_mm > 0.0 {
                        put(&mut out, "menovitý priemer", Known::Raw(p.nominal_mm));
                    }
                    if p.outer_mm > 0.0 {
                        put(&mut out, "vonkajší priemer", Known::Raw(p.outer_mm));
                        put(&mut out, "priemer", Known::Len(p.outer_mm / 1000.0));
                    }
                    if p.inner_mm > 0.0 {
                        put(&mut out, "vnútorný priemer", Known::Raw(p.inner_mm));
                    }
                    if p.outer_mm > p.inner_mm && p.inner_mm > 0.0 {
                        put(
                            &mut out,
                            "hrúbka steny",
                            Known::Raw((p.outer_mm - p.inner_mm) / 2.0),
                        );
                    }
                }
            }
            // the round pipe's template asks an air flow of every pipe:
            // a water, heating or gas pipe carries no air
            if !p.kind().is_air() {
                put(
                    &mut out,
                    "prietok vzduchu",
                    Known::NotApplicable("rúra nevedie vzduch"),
                );
            }
            if let Some((bar, stage)) = PIPE_PRESSURE
                .get()
                .and_then(|f| f(&p.pipe_type, p.nominal_mm, p.kind()))
            {
                put(&mut out, "menovitý tlak", Known::Raw(bar));
                if let Some(stage) = stage {
                    put(&mut out, "tlakový stupeň", Known::Text(stage));
                }
            }
            let ins = p.insulation();
            put(&mut out, "tepelná izolácia", Known::Bool(ins > 0.0));
            if ins > 0.0 {
                put(&mut out, "hrúbka izolácie", Known::Len(ins / 1000.0));
            }
        }
        ElementKind::Valve(v) => {
            if let Some(pipe) = v.host(model) {
                put(
                    &mut out,
                    "označenie systému",
                    Known::Text(pipe.system.clone()),
                );
                if pipe.nominal_mm > 0.0 {
                    put(&mut out, "menovitý priemer", Known::Raw(pipe.nominal_mm));
                }
                if let Some(s) = pipe.system_def() {
                    put(&mut out, "druh systému", Known::Text(system_name(s.code)));
                    put(&mut out, "typ média", Known::Text(system_name(s.code)));
                }
                if let Some(l) = level_name(model, Some(pipe.level)) {
                    put(&mut out, "podlažie", Known::Text(l));
                }
            }
            if let Some(k) = v.kind_def() {
                put(
                    &mut out,
                    "typové označenie",
                    Known::Text(k.name.to_string()),
                );
                put(&mut out, "druh armatúry", Known::Text(k.name.to_string()));
            }
        }
        ElementKind::Object(_) => {
            if let Some(t) = crate::objects::type_of(model, e) {
                let s = if crate::prewall::of(model, e).is_some() {
                    fixture_size(t)
                } else {
                    t.size()
                };
                put(&mut out, "šírka", Known::Len(s.x));
                put(&mut out, "dĺžka", Known::Len(s.y));
                put(&mut out, "výška", Known::Len(s.z));
                put(
                    &mut out,
                    "rozmery",
                    Known::Text(format!(
                        "{:.0} × {:.0} × {:.0} mm",
                        s.x * 1000.0,
                        s.y * 1000.0,
                        s.z * 1000.0
                    )),
                );
            }
            if let Some(t) = e.of_type.as_ref().and_then(|t| model.get(t.id)) {
                put(&mut out, "typové označenie", Known::Text(t.name.clone()));
            }
            // fire equipment: its data sheet's figures
            if let Some(f) = crate::objects::type_of(model, e).and_then(|t| t.fire.as_ref()) {
                if f.is_hose() {
                    if f.hose_m > 0.0 {
                        put(&mut out, "dĺžka hadice [m]", Known::Len(f.hose_m));
                    }
                    if f.hose_mm > 0.0 {
                        put(
                            &mut out,
                            "menovitý priemer hadice",
                            Known::Len(f.hose_mm / 1000.0),
                        );
                    }
                } else {
                    use crate::objects::FireAgent as A;
                    let agent = match f.agent {
                        A::Powder => "prášok",
                        A::Water => "voda",
                        A::Co2 => "CO2",
                        A::Foam => "pena",
                    };
                    put(&mut out, "druh hasiva", Known::Text(agent.into()));
                    if !f.rating.is_empty() {
                        put(&mut out, "hasiaca schopnosť", Known::Text(f.rating.clone()));
                    }
                    // its top, where its handle is, above its floor
                    if let (ElementKind::Object(o), Some(t)) =
                        (&e.kind, crate::objects::type_of(model, e))
                    {
                        let floor = model.level(o.level).map_or(0.0, |l| l.elevation);
                        let top = crate::objects::base_z_of(model, o, t) - floor + t.bounds().1.z;
                        put(&mut out, "výška rukoväte nad podlahou", Known::Len(top));
                    }
                }
            }
            // a KORADO radiator or towel radiator: its output at
            // 75/65/20 °C from KORADO's tables
            if let Some(h) = crate::objects::type_of(model, e)
                .and_then(|t| t.catalogue.as_deref())
                .and_then(crate::catalogue::radiators::Heater::of_key)
            {
                if h.nominal_w() > 0.0 {
                    put(&mut out, "menovitý výkon", Known::Raw(h.nominal_w()));
                }
            }
        }
        ElementKind::Footing(f) => match f.kind {
            crate::FootingKind::Strip => {
                put(&mut out, "šírka", Known::Len(f.width));
                put(&mut out, "výška", Known::Len(f.thickness));
                put(
                    &mut out,
                    "plocha prierezu",
                    Known::Area(f.width * f.thickness),
                );
                put(&mut out, "dĺžka", Known::Len(f.start.distance(f.end)));
            }
            crate::FootingKind::Pad => {
                put(&mut out, "šírka", Known::Len(f.width));
                put(&mut out, "dĺžka", Known::Len(f.length));
                put(&mut out, "hrúbka", Known::Len(f.thickness));
                put(&mut out, "výška", Known::Len(f.thickness));
                put(&mut out, "obvod", Known::Len(2.0 * (f.width + f.length)));
                put(&mut out, "plocha", Known::Area(f.width * f.length));
                put(
                    &mut out,
                    "objem",
                    Known::Vol(f.width * f.length * f.thickness),
                );
            }
            crate::FootingKind::Pile => {
                let r = f.width / 2.0;
                put(&mut out, "priemer", Known::Len(f.width));
                put(&mut out, "dĺžka", Known::Len(f.thickness));
                put(
                    &mut out,
                    "plocha prierezu",
                    Known::Area(std::f64::consts::PI * r * r),
                );
                put(
                    &mut out,
                    "objem",
                    Known::Vol(std::f64::consts::PI * r * r * f.thickness),
                );
            }
        },
        ElementKind::Fence(f) => {
            put(&mut out, "dĺžka", Known::Len(f.layout(model).length));
            put(&mut out, "výška", Known::Len(f.top()));
        }
        ElementKind::RetainingWall(w) => {
            let q = w.quantities(model);
            let (lo, hi) = w.span(model);
            put(
                &mut out,
                "typ opornej steny",
                Known::Text("uholníková".into()),
            );
            put(&mut out, "dĺžka", Known::Len(q.length));
            put(&mut out, "výška", Known::Len(hi - lo));
            put(&mut out, "hrúbka", Known::Len(w.thickness));
            put(&mut out, "plocha", Known::Area(q.face));
            put(&mut out, "objem", Known::Vol(q.volume));
        }
        // a board of insulation or render: its thickness and what its
        // material gives
        ElementKind::Column(crate::Column {
            profile: crate::Profile::Rectangle { width, depth },
            material,
            piece,
            framing: None,
            section: None,
            ..
        }) if piece.is_some() || insulates(model, *material) => {
            board_values(&mut out, model, width.min(*depth), *material);
        }
        ElementKind::Beam(b)
            if b.framing.is_none()
                && b.section.is_none()
                && (b.piece.is_some() || insulates(model, b.material)) =>
        {
            board_values(&mut out, model, b.width.min(b.depth), b.material);
        }
        ElementKind::Escalator(x) => {
            let rise = x.rise_in(model);
            let run = if x.inclination > 0.0 {
                rise / x.inclination.to_radians().sin()
            } else {
                x.length
            };
            put(&mut out, "dĺžka", Known::Len(run));
            put(&mut out, "výška", Known::Len(rise));
            put(&mut out, "šírka", Known::Len(x.width));
        }
        ElementKind::Flashing(f) => {
            use crate::flashing::{downpipe_length, DownpipeProfile, FlashingItem};
            let rain = || Known::Text(system_name("D"));
            match &f.item {
                FlashingItem::Gutter(g) => {
                    put(&mut out, "druh systému", rain());
                    put(&mut out, "dĺžka", Known::Len(g.length()));
                    put(&mut out, "šírka", Known::Len(g.width()));
                    put(&mut out, "výška", Known::Len(g.depth()));
                }
                FlashingItem::Downpipe(d) => {
                    let size = d.size_mm / 1000.0;
                    put(&mut out, "druh systému", rain());
                    put(&mut out, "dĺžka", Known::Len(downpipe_length(model, d)));
                    if d.profile == DownpipeProfile::Round {
                        put(&mut out, "menovitý priemer", Known::Raw(d.size_mm));
                        put(&mut out, "priemer", Known::Len(size));
                    } else {
                        put(&mut out, "šírka", Known::Len(size));
                        put(&mut out, "výška", Known::Len(size));
                    }
                    // rainwater runs down it by itself, and no air
                    let open = "beztlakové potrubie";
                    put(&mut out, "menovitý tlak", Known::NotApplicable(open));
                    put(&mut out, "tlakový stupeň", Known::NotApplicable(open));
                    put(
                        &mut out,
                        "prietok vzduchu",
                        Known::NotApplicable("nevedie vzduch"),
                    );
                }
                FlashingItem::Outlet(_) => put(&mut out, "druh systému", rain()),
                _ => {}
            }
        }
        ElementKind::Column(c) => {
            put(&mut out, "výška", Known::Len(c.height_in(model)));
            match &c.section {
                Some(s) => section_values(&mut out, s, "šírka", "dĺžka"),
                None => {
                    put(&mut out, "plocha prierezu", Known::Area(c.profile.area()));
                    match c.profile {
                        crate::Profile::Rectangle { width, depth } => {
                            put(&mut out, "typ prierezu", Known::Text("obdĺžnikový".into()));
                            put(&mut out, "šírka", Known::Len(width));
                            put(&mut out, "obvod", Known::Len(2.0 * (width + depth)));
                        }
                        crate::Profile::Round { diameter } => {
                            put(&mut out, "typ prierezu", Known::Text("kruhový".into()));
                            put(&mut out, "šírka", Known::Len(diameter));
                            put(&mut out, "priemer", Known::Len(diameter));
                            put(
                                &mut out,
                                "obvod",
                                Known::Len(std::f64::consts::PI * diameter),
                            );
                        }
                    }
                    put(&mut out, "rozmery prierezu", Known::Text(c.profile.label()));
                }
            }
        }
        ElementKind::Beam(b) => {
            match &b.section {
                Some(s) => section_values(&mut out, s, "šírka", "výška prierezu"),
                None => {
                    put(&mut out, "typ prierezu", Known::Text("obdĺžnikový".into()));
                    put(&mut out, "šírka", Known::Len(b.width));
                    put(&mut out, "výška prierezu", Known::Len(b.depth));
                    put(&mut out, "plocha prierezu", Known::Area(b.width * b.depth));
                }
            }
            put(&mut out, "dĺžka", Known::Len(b.length()));
            // a post, strut or knee brace: a column's own measures
            if b.framing
                .as_ref()
                .is_some_and(|f| role_class(f.role) == "ULD001")
            {
                put(&mut out, "výška", Known::Len((b.rise[1] - b.rise[0]).abs()));
                if b.section.is_none() {
                    put(&mut out, "obvod", Known::Len(2.0 * (b.width + b.depth)));
                }
            }
        }
        ElementKind::Lift(l) => {
            let lay = l.layout(model);
            let stops = lay.stops.iter().filter(|s| !s.doors.is_empty()).count();
            let size = |v: &[f64]| {
                v.iter()
                    .map(|v| format!("{:.0}", v * 1000.0))
                    .collect::<Vec<_>>()
                    .join(" × ")
            };
            let persons = f64::from(l.persons_in());
            put(&mut out, "kapacita – cestujúci", Known::Raw(persons));
            put(&mut out, "kapacita – počet osôb", Known::Raw(persons));
            put(&mut out, "kapacita – nosnosť", Known::Raw(l.load));
            put(&mut out, "počet staníc", Known::Raw(stops as f64));
            put(&mut out, "priechodná šírka", Known::Len(l.door[0]));
            put(&mut out, "priechodná výška", Known::Len(l.door[1]));
            put(&mut out, "rozmery šachty", Known::Text(size(&lay.clear)));
            put(&mut out, "rýchlosť", Known::Raw(l.speed));
            put(
                &mut out,
                "vnútorná veľkosť kabíny",
                Known::Text(size(&l.car)),
            );
            put(&mut out, "výťah evakuačný", Known::Bool(l.evacuation));
            put(&mut out, "výťah požiarny", Known::Bool(l.fire));
            put(&mut out, "zdvih", Known::Len(l.travel(model)));
            put(
                &mut out,
                "výška zdvihu zdvíhacieho zariadenia",
                Known::Len(l.travel(model)),
            );
        }
        ElementKind::Stair(s) => {
            put(&mut out, "šírka", Known::Len(s.width));
            put(&mut out, "hrúbka", Known::Len(s.waist));
        }
        ElementKind::Railing(r) => {
            let len = r.length(model);
            put(&mut out, "výška", Known::Len(r.height));
            if len > 0.0 {
                put(&mut out, "dĺžka", Known::Len(len));
                put(&mut out, "plocha", Known::Area(len * r.height));
            }
            put(&mut out, "šírka", Known::Len(crate::members::RAIL_SIZE));
        }
        ElementKind::Site(s) => {
            if let crate::SiteForm::Plant { height, canopy, .. } = &s.form {
                put(&mut out, "výška", Known::Len(*height));
                put(&mut out, "šírka", Known::Len(*canopy));
            }
            if let crate::SiteForm::Earthwork { bottom, .. } = &s.form {
                if let Some(v) = cx.dug.get(&e.id).filter(|v| **v > 0.0) {
                    put(&mut out, "objem", Known::Vol(*v));
                }
                // under the level it is drawn on
                if *bottom < 0.0 {
                    put(&mut out, "hĺbka", Known::Len(-bottom));
                }
            }
        }
        _ => {}
    }
    if let Some(m) = cx.marks.get(&e.id) {
        put(&mut out, "označenie", Known::Text(m.clone()));
    }
    // U of what a wall, slab or roof is built of (STN EN ISO 6946)
    if let Some(u) = crate::thermal::of_element(model, e).and_then(|t| t.u) {
        out.push((
            "súčiniteľ prechodu tepla – navrhnutý",
            Known::Raw(u),
            Source::Calc,
        ));
    }
    // the calculations' results
    for (_, values) in crate::results::of(model, e.id) {
        for v in values {
            // the feeder written with the circuits, on the main board
            if let crate::results::Val::Text(text) = &v.value {
                let name = match v.key.as_str() {
                    "board_main_breaker" => "veľkosť hlavného istenia odberného miesta",
                    "board_voltage" => "napäťová hladina elektrickej sústavy",
                    _ => continue,
                };
                if !out.iter().any(|(x, _, _)| *x == name) {
                    out.push((name, Known::Text(text.clone()), Source::Calc));
                }
                continue;
            }
            let Some(n) = v.number() else { continue };
            let is_air = matches!(&e.kind, ElementKind::Pipe(p) if p.kind().is_air());
            let (name, val) = match v.key.as_str() {
                "phi_hl" => ("tepelná strata", to_kw(n, v.unit)),
                "phi_c" => ("tepelná záťaž", to_kw(n, v.unit)),
                "ti" => ("teplota priestorová", n),
                "air_supply" => ("prietok vzduchu – prívod", to_m3h(n, v.unit)),
                "air_exhaust" => ("prietok vzduchu – odvod", to_m3h(n, v.unit)),
                "flow" if is_air => ("prietok vzduchu", to_m3h(n, v.unit)),
                "flow" => ("prietok", to_m3h(n, v.unit)),
                "loss" => ("tlaková strata", to_kpa(n, v.unit)),
                "kv" => ("prietokový súčiniteľ kv", n),
                "power" => ("menovitý výkon", to_w(n, v.unit)),
                _ => continue,
            };
            if !out.iter().any(|(x, _, _)| *x == name) {
                out.push((name, Known::Raw(val), Source::Calc));
            }
            if v.key == "power" && !out.iter().any(|(x, _, _)| *x == "vykurovací výkon") {
                out.push((
                    "vykurovací výkon",
                    Known::Raw(to_w(n, v.unit)),
                    Source::Calc,
                ));
            }
        }
    }
    out
}

/// The values of a board `thick` metres thick of `material`.
fn board_values(
    out: &mut Vec<(&'static str, Known, Source)>,
    model: &Model,
    thick: f64,
    material: Option<ElementId>,
) {
    put(out, "hrúbka", Known::Len(thick));
    let Some(ElementKind::Material(m)) = material.and_then(|id| model.get(id)).map(|e| &e.kind)
    else {
        return;
    };
    for (name, v) in [
        ("súčiniteľ tepelnej vodivosti – navrhnutý", m.lambda),
        ("faktor difúzneho odporu", m.mu),
        ("objemová hmotnosť", m.density),
    ] {
        if let Some(v) = v.filter(|v| *v > 0.0) {
            put(out, name, Known::Raw(v));
        }
    }
}

/// A window's or door's leaves (the fields that open), how they open,
/// the active leaf's width, a door's clear passage and its fire closure.
fn joinery_values(out: &mut Vec<(&'static str, Known, Source)>, o: &crate::Opening) {
    use crate::joinery;
    use crate::LeafOp;
    let door = o.kind == crate::OpeningKind::Door;
    let (fields, _) =
        joinery::division_of(o).layout_of(door, o.width, o.height, joinery::frame_width(o));
    let opens: Vec<_> = fields
        .iter()
        .filter(|f| f.sash.op != LeafOp::Fixed)
        .collect();
    put(out, "počet krídel", Known::Raw(opens.len() as f64));
    let words: Vec<String> = fields.iter().map(|f| op_words(f.sash.op)).collect();
    let mut kinds: Vec<String> = vec![];
    for w in words {
        if !kinds.contains(&w) {
            kinds.push(w);
        }
    }
    put(
        out,
        "typ otvárania",
        Known::Text(format!("{} ({})", kinds.join(" + "), joinery::operation(o))),
    );
    // the active leaf: the widest that opens; an undivided door's is its
    // leaf's nominal width
    let active = match (&o.division, &o.door, door) {
        (None, Some(d), true) => Some(d.nom_width),
        _ => opens.iter().map(|f| f.x1 - f.x0).reduce(f64::max),
    };
    match active.filter(|w| *w > 0.0) {
        Some(w) => put(out, "šírka aktívneho krídla", Known::Len(w)),
        None if opens.is_empty() => put(
            out,
            "šírka aktívneho krídla",
            Known::NotApplicable("nemá, pevné zasklenie"),
        ),
        None => {}
    }
    // a garage door's is what its frame leaves of the opening
    let clear = if o.is_garage() {
        let fw = joinery::frame_width(o);
        Some((o.width - 2.0 * fw, o.height - fw))
    } else {
        joinery::clear_passage(o)
    };
    if let Some((w, h)) = clear {
        put(out, "priechodná šírka", Known::Len(w));
        put(out, "priechodná výška", Known::Len(h));
    }
    if let Some(p) = &o.performance {
        if let Some(u) = p.uw {
            put(out, "súčiniteľ prechodu tepla – navrhnutý", Known::Raw(u));
        }
        if let Some(g) = p.g {
            put(out, "solárny faktor", Known::Raw(g));
        }
        if let Some(t) = p.tv {
            put(out, "svetelný činiteľ prestupu", Known::Raw(t));
        }
        if let Some(r) = p.rw {
            put(out, "vážená nepriezvučnosť", Known::Raw(r));
        }
        if !p.product.trim().is_empty() {
            put(out, "typové označenie", Known::Text(p.product.clone()));
        }
    }
    match o.door.as_ref().and_then(|d| d.fire.as_ref()) {
        Some(f) => {
            // "EW 30/D3": the criterion, the minutes, the kind of
            // construction, as designed
            let (criterion, minutes, kind) = fire_parts(&f.rating);
            if let Some(c) = criterion {
                put(
                    out,
                    "požiarna odolnosť – navrhnutá – kritérium",
                    Known::Text(c),
                );
            }
            if let Some(t) = minutes {
                put(out, "požiarna odolnosť – navrhnutá – čas", Known::Text(t));
            }
            if let Some(k) = kind {
                put(
                    out,
                    "požiarna odolnosť – navrhnutá – druh konštrukcie",
                    Known::Text(k),
                );
            }
            put(out, "samozatvárač", Known::Bool(f.self_closing));
            put(out, "dymotesnosť", Known::Bool(f.smoke_tight));
        }
        // no fire closure: none of it is asked
        None => {
            let why = if door {
                "nie je požiarny uzáver"
            } else {
                "okno nie je požiarny uzáver"
            };
            for name in FIRE_CLOSURE {
                put(out, name, Known::NotApplicable(why));
            }
        }
    }
}

/// The properties of a fire closure, none of them asked where a door or
/// window is not one.
const FIRE_CLOSURE: [&str; 6] = [
    "požiarna odolnosť – deklarovaná – čas",
    "požiarna odolnosť – navrhnutá – kritérium",
    "požiarna odolnosť – navrhnutá – čas",
    "požiarna odolnosť – požadovaná – čas",
    "samozatvárač",
    "dymotesnosť",
];

/// A fire resistance as written ("EW 30/D3", "EI 45 C"): its criterion
/// ("EW"), its minutes ("30") and the kind of construction after the
/// slash ("D3"), each where it is there.
fn fire_parts(rating: &str) -> (Option<String>, Option<String>, Option<String>) {
    let (main, kind) = match rating.split_once('/') {
        Some((m, k)) => (m, Some(k.trim().to_string()).filter(|k| !k.is_empty())),
        None => (rating, None),
    };
    let words: Vec<&str> = main.split([' ', '-']).filter(|w| !w.is_empty()).collect();
    match words
        .iter()
        .position(|w| w.chars().all(|c| c.is_ascii_digit()))
    {
        Some(i) => {
            let criterion = words[..i].join(" ");
            (
                Some(criterion).filter(|c| !c.is_empty()),
                Some(words[i].to_string()),
                kind,
            )
        }
        None => (
            Some(main.trim().to_string()).filter(|c| !c.is_empty()),
            None,
            kind,
        ),
    }
}

/// How a field opens, in words (left and right seen from outside).
fn op_words(op: crate::LeafOp) -> String {
    use crate::LeafOp::*;
    match op {
        Fixed => "pevné zasklenie",
        TurnLeft => "otváravé ľavé",
        TurnRight => "otváravé pravé",
        Tilt => "sklopné",
        TiltTurnLeft => "otváravo-sklopné ľavé",
        TiltTurnRight => "otváravo-sklopné pravé",
        TopHung => "výklopné",
        SlideLeft => "posuvné ľavé",
        SlideRight => "posuvné pravé",
        LiftSlideLeft => "zdvižno-posuvné ľavé",
        LiftSlideRight => "zdvižno-posuvné pravé",
        DoorLeft => "otočné ľavé",
        DoorRight => "otočné pravé",
    }
    .to_string()
}

/// A library section's type, area, perimeter and extents (`across` along
/// its x, `up` along its y).
fn section_values(
    out: &mut Vec<(&'static str, Known, Source)>,
    s: &crate::members::Section,
    across: &'static str,
    up: &'static str,
) {
    if !s.name.trim().is_empty() {
        put(out, "typ prierezu", Known::Text(s.name.clone()));
    }
    let p = &s.points;
    if p.len() < 3 {
        return;
    }
    let (mut area, mut per) = (0.0_f64, 0.0_f64);
    let (mut lo, mut hi) = (p[0], p[0]);
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        area += a.perp_dot(b) / 2.0;
        per += a.distance(b);
        lo = lo.min(a);
        hi = hi.max(a);
    }
    put(out, "plocha prierezu", Known::Area(area.abs()));
    put(out, "obvod", Known::Len(per));
    put(out, across, Known::Len(hi.x - lo.x));
    put(out, up, Known::Len(hi.y - lo.y));
}

fn to_kw(v: f64, u: crate::results::Unit) -> f64 {
    u.si(v) / 1000.0
}
fn to_w(v: f64, u: crate::results::Unit) -> f64 {
    u.si(v)
}
fn to_m3h(v: f64, u: crate::results::Unit) -> f64 {
    u.si(v) * 3600.0
}
fn to_kpa(v: f64, u: crate::results::Unit) -> f64 {
    u.si(v) / 1000.0
}

fn to_value(prop: &Prop, k: &Known) -> Option<Value> {
    Some(match (prop.kind, k) {
        (PropKind::Number, Known::Len(m)) => Value::Num(length_in(prop, *m)),
        (PropKind::Number, Known::Area(a)) => Value::Num(area_in(prop, *a)),
        (PropKind::Number, Known::Vol(v)) => Value::Num(volume_in(prop, *v)),
        (PropKind::Number, Known::Raw(v)) => Value::Num(*v),
        (PropKind::Integer, Known::Raw(v)) => Value::Int(v.round() as i64),
        (PropKind::Bool, Known::Bool(b)) => Value::Bool(*b),
        (PropKind::Text | PropKind::Date, Known::Text(t)) if !t.trim().is_empty() => {
            Value::Text(t.clone())
        }
        _ => return None,
    })
}

/// One property of an element's class with its value, if it has one.
#[derive(Clone, Debug, PartialEq)]
pub struct Filled {
    pub prop: &'static Prop,
    pub value: Option<(Value, Source)>,
    /// Asked for in the project's phases.
    pub required: bool,
}

/// Every property of an element's class, the required ones first, with
/// what is known of each.
pub fn filled(
    model: &Model,
    cx: &Ctx,
    e: &crate::Element,
) -> Option<(&'static Class, Vec<Filled>)> {
    let c = class_in(model, &cx.data, e)?;
    let known = known(model, cx, e);
    Some((c, fill(c, &cx.phases, &known, cx.data.of(e.id))))
}

/// A class's properties, each typed in or known.
fn fill(
    c: &'static Class,
    phases: &[Phase],
    known: &[(&'static str, Known, Source)],
    typed: Option<&Entry>,
) -> Vec<Filled> {
    let req: Vec<usize> = c.required(phases).iter().map(|p| p.index).collect();
    let mut out: Vec<Filled> = c
        .all_props()
        .into_iter()
        .map(|p| {
            let value = typed
                .and_then(|t| t.value(p.name))
                .and_then(|t| Value::parse(p, t))
                .map(|v| (v, Source::Typed))
                .or_else(|| {
                    known
                        .iter()
                        .find(|(n, _, _)| *n == p.name)
                        .and_then(|(_, k, s)| match k {
                            Known::NotApplicable(why) => {
                                Some((Value::Text(why.to_string()), Source::NotApplicable))
                            }
                            _ => to_value(p, k).map(|v| (v, *s)),
                        })
                });
            Filled {
                prop: p,
                value,
                required: req.contains(&p.index),
            }
        })
        .collect();
    out.sort_by_key(|f| !f.required);
    out
}

/// A gate of a fence, an item of its own in the standard.
#[derive(Clone, Debug, PartialEq)]
pub struct FencedGate {
    /// Which of the fence's gates.
    pub gate: usize,
    pub name: &'static str,
    pub class: &'static Class,
    pub props: Vec<Filled>,
}

/// The gates of fence `f` that stand in it: the fence is fencing, each of
/// them a gate.
pub fn fence_gates(model: &Model, phases: &[Phase], f: &crate::fence::Fence) -> Vec<FencedGate> {
    use crate::fence::GateKind;
    let Some(class) = class("QQF001") else {
        return vec![];
    };
    f.layout(model)
        .gates
        .iter()
        .map(|place| {
            let g = &f.gates[place.gate];
            let (name, opens) = match g.kind {
                GateKind::Wicket => ("bránka", "otváravá, jednokrídlová"),
                GateKind::Double => ("dvojkrídlová brána", "otváravá, dvojkrídlová"),
                GateKind::Sliding => ("posuvná brána", "posuvná na koľajnici"),
                GateKind::Cantilever => ("samonosná posuvná brána", "posuvná, samonosná"),
            };
            let leaves = if g.kind == GateKind::Double { 2.0 } else { 1.0 };
            let mut known = vec![];
            put(&mut known, "počet krídel", Known::Raw(leaves));
            let drive = if g.motor { ", s pohonom" } else { "" };
            put(
                &mut known,
                "typ otvárania",
                Known::Text(format!("{opens}{drive}")),
            );
            put(&mut known, "šírka", Known::Len(place.width()));
            put(&mut known, "výška", Known::Len(place.top - place.ground));
            // a sliding leaf is longer than the passage
            let leaf = if g.kind.slides() {
                g.leaf()
            } else {
                place.width() / leaves
            };
            put(&mut known, "šírka aktívneho krídla", Known::Len(leaf));
            FencedGate {
                gate: place.gate,
                name,
                class,
                props: fill(class, phases, &known, None),
            }
        })
        .collect()
}

/// A wall-hung WC's own size, less its pre-wall and the frame in it: the
/// pan with its seat.
fn fixture_size(t: &crate::objects::ObjectType) -> glam::DVec3 {
    let mut t = t.clone();
    t.parts
        .retain(|p| p.name == "Pan" || p.name == "Seat and lid");
    t.size()
}

/// The pre-wall of a wall-hung WC, an item of its own in the standard: the
/// WC is a sanitary fixture, its plasterboard pre-wall a lining (the
/// standard's material "obklady – sádrokarton": "předstěny a opláštění
/// instalačních jader"; George 2026-12-29).
pub fn prewall(model: &Model, phases: &[Phase], e: &crate::Element) -> Option<FencedGate> {
    let class = class("NCB001")?;
    let (_, Some(p)) = crate::prewall::of(model, e)? else {
        return None;
    };
    let mut known = vec![];
    put(&mut known, "plocha", Known::Area(p.area()));
    put(&mut known, "hrúbka", Known::Len(crate::prewall::SHEATHING));
    put(&mut known, "šírka", Known::Len(p.width()));
    put(&mut known, "výška", Known::Len(p.height));
    put(&mut known, "hĺbka", Known::Len(p.depth));
    put(
        &mut known,
        "objem",
        Known::Vol(p.area() * crate::prewall::SHEATHING),
    );
    put(
        &mut known,
        "technológia realizácie",
        Known::Text(
            "montovaná, 2 × 12,5 mm sadrokartónová doska impregnovaná (H2) na kovovej konštrukcii"
                .into(),
        ),
    );
    if let Some(mu) = crate::drywall::material("rigips-rbi").and_then(|m| m.mu) {
        put(&mut known, "faktor difúzneho odporu", Known::Raw(mu));
    }
    let why = "nepožaduje sa";
    for name in [
        "súčiniteľ prechodu tepla – navrhnutý",
        "vzduchová nepriezvučnosť – navrhnutá",
    ] {
        put(&mut known, name, Known::NotApplicable(why));
    }
    Some(FencedGate {
        gate: 0,
        name: "predstena",
        class,
        props: fill(class, phases, &known, None),
    })
}

/// The properties of a system's class with what is typed in.
pub fn filled_system(
    model: &Model,
    d: &DssData,
    code: &str,
) -> Option<(&'static Class, Vec<Filled>)> {
    let c = system_class_in(d, code)?;
    let phases = project_phases(model);
    let req: Vec<usize> = c.required(&phases).iter().map(|p| p.index).collect();
    let typed = d.system(code);
    let mut out: Vec<Filled> = c
        .all_props()
        .into_iter()
        .map(|p| {
            let value = typed
                .and_then(|t| t.value(p.name))
                .and_then(|t| Value::parse(p, t))
                .map(|v| (v, Source::Typed))
                .or_else(|| {
                    (p.name == "označenie systému")
                        .then(|| (Value::Text(code.to_string()), Source::Model))
                });
            Filled {
                prop: p,
                value,
                required: req.contains(&p.index),
            }
        })
        .collect();
    out.sort_by_key(|f| !f.required);
    Some((c, out))
}

/// The building's properties with what is typed in or known.
pub fn filled_building(model: &Model, d: &DssData) -> Option<(&'static Class, Vec<Filled>)> {
    let c = building_class(model, d)?;
    let phases = project_phases(model);
    let req: Vec<usize> = c.required(&phases).iter().map(|p| p.index).collect();
    let info = model.project_info().map(|(_, p)| p.clone());
    let above = model
        .iter()
        .filter(|e| matches!(&e.kind, ElementKind::Level(l) if l.elevation > -0.5))
        .count();
    let below = model
        .iter()
        .filter(|e| matches!(&e.kind, ElementKind::Level(l) if l.elevation <= -0.5))
        .count();
    let mut out: Vec<Filled> = c
        .all_props()
        .into_iter()
        .map(|p| {
            let typed = d
                .building
                .value(p.name)
                .and_then(|t| Value::parse(p, t))
                .map(|v| (v, Source::Typed));
            let known = match p.name {
                "názov stavby" => info
                    .as_ref()
                    .filter(|i| !i.name.is_empty())
                    .map(|i| Value::Text(i.name.clone())),
                "miesto stavby" => info
                    .as_ref()
                    .filter(|i| !i.cadastre.is_empty() || !i.parcels.is_empty())
                    .map(|i| {
                        Value::Text(format!("{} {}", i.cadastre, i.parcels).trim().to_string())
                    }),
                "počet nadzemných podlaží" if above > 0 => Some(Value::Int(above as i64)),
                "počet podzemných podlaží" => Some(Value::Int(below as i64)),
                _ => None,
            };
            Filled {
                prop: p,
                value: typed.or(known.map(|v| (v, Source::Model))),
                required: req.contains(&p.index),
            }
        })
        .collect();
    out.sort_by_key(|f| !f.required);
    Some((c, out))
}

/// How the model stands against the standard: elements without a class,
/// and required properties without a value, element by element.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Check {
    pub classified: usize,
    pub unclassified: Vec<ElementId>,
    /// Those the standard has no class for ([`outside`]).
    pub outside: Vec<ElementId>,
    pub missing: Vec<(ElementId, Vec<&'static str>)>,
}

/// Is it a building element the standard is about (not a view, a
/// dimension, a material...)?
pub fn is_classifiable(e: &crate::Element) -> bool {
    matches!(
        e.kind,
        ElementKind::Wall(_)
            | ElementKind::Slab(_)
            | ElementKind::Opening(_)
            | ElementKind::Shaft(_)
            | ElementKind::Column(_)
            | ElementKind::Beam(_)
            | ElementKind::Roof(_)
            | ElementKind::Stair(_)
            | ElementKind::Lift(_)
            | ElementKind::Escalator(_)
            | ElementKind::RetainingWall(_)
            | ElementKind::Fence(_)
            | ElementKind::Railing(_)
            | ElementKind::Footing(_)
            | ElementKind::Ceiling(_)
            | ElementKind::Soffit(_)
            | ElementKind::Flashing(_)
            | ElementKind::RoofWindow(_)
            | ElementKind::Room(_)
            | ElementKind::Site(_)
            | ElementKind::Pipe(_)
            | ElementKind::Valve(_)
            | ElementKind::Circuit(_)
            | ElementKind::Object(_)
            | ElementKind::Part(_)
            | ElementKind::FreeMesh(_)
    )
}

/// The standard has no class for it, so none is to be looked for: the
/// ground itself, a washing machine, and the cars and people that only
/// give scale.
pub fn outside(model: &Model, e: &crate::Element) -> bool {
    match &e.kind {
        ElementKind::Site(s) => matches!(
            s.form,
            crate::SiteForm::Terrain { .. } | crate::SiteForm::Building { .. }
        ),
        ElementKind::Object(_) => crate::objects::type_of(model, e).is_some_and(|t| {
            let key = t.catalogue.as_deref().unwrap_or("");
            match (t.ifc.class.as_str(), t.ifc.predefined.as_str()) {
                ("IfcElectricAppliance", "WASHINGMACHINE") => true,
                ("IfcFurniture", "NOTDEFINED") => {
                    ["car", "person", "child"].iter().any(|w| key.contains(w))
                }
                _ => false,
            }
        }),
        _ => false,
    }
}

pub fn check(model: &Model) -> Check {
    let cx = Ctx::new(model);
    let mut out = Check::default();
    for e in model.iter().filter(|e| is_classifiable(e)) {
        if let ElementKind::Part(p) = &e.kind {
            if p.void {
                continue;
            }
        }
        match filled(model, &cx, e) {
            Some((_, props)) => {
                out.classified += 1;
                let miss: Vec<&'static str> = props
                    .iter()
                    .filter(|f| f.required && f.value.is_none())
                    .map(|f| f.prop.name)
                    .collect();
                if !miss.is_empty() {
                    out.missing.push((e.id, miss));
                }
            }
            None if outside(model, e) => out.outside.push(e.id),
            None => out.unclassified.push(e.id),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A newer standard read as it is: a property it adds shows by its
    /// Czech name until translated, an earlier name reads as the new one,
    /// an earlier class code as the new class.
    #[test]
    fn a_newer_standard_takes_effect_without_the_program() {
        let mut std: serde_json::Value = serde_json::from_str(BUILT_IN_STANDARD).unwrap();
        let props = std["vlastnosti"].as_array_mut().unwrap();
        props.push(serde_json::json!({"n": "nová vlastnost", "t": "číslo", "j": ["měsíc"]}));
        let new = props.len() - 1;
        for g in std["skupiny"].as_array_mut().unwrap() {
            for t in g["sablony"].as_array_mut().unwrap() {
                if t["k"] == "QQC001" && t.get("sf").is_none() {
                    t["ip"].as_array_mut().unwrap().push(new.into());
                }
            }
        }
        let std: Standard = serde_json::from_value(std).unwrap();
        let local: Local = serde_json::from_str(BUILT_IN_LOCAL).unwrap();
        let t = build(&std, &local);
        let door = t.classes.iter().find(|c| c.code == "QQC001").unwrap();
        let p = &t.props[*door.permit.last().unwrap()];
        assert_eq!(p.name, "nová vlastnost");
        assert_eq!(p.kind, PropKind::Number);
        assert_eq!(p.units, vec!["mesiac"]);
        assert_eq!(current_name("typ systému"), "druh systému");
        assert_eq!(class("XDC010").map(|c| c.code), Some("XDC002"));
        let mut e = Entry::default();
        e.values.push(("typ systému".into(), "vodovod".into()));
        assert_eq!(e.value("druh systému"), Some("vodovod"));
        e.set_value("druh systému", "kanalizácia");
        assert_eq!(
            e.values,
            vec![("druh systému".to_string(), "kanalizácia".to_string())]
        );
        assert_eq!(
            fire_parts("EW 30/D3"),
            (Some("EW".into()), Some("30".into()), Some("D3".into()))
        );
        assert_eq!(
            fire_parts("EI 45-C"),
            (Some("EI".into()), Some("45".into()), None)
        );
    }

    /// A downloaded standard is shown before it is taken: what is the
    /// same as in use changes nothing, a newer one names what changes.
    #[test]
    fn a_downloaded_standard_is_previewed() {
        let same = preview(BUILT_IN_STANDARD).unwrap();
        assert!(!same.newer);
        assert_eq!(same.classes_found, same.classes_total);
        assert!(
            same.changed.is_empty() && same.untranslated.is_empty(),
            "{same:?}"
        );
        let mut std: serde_json::Value = serde_json::from_str(BUILT_IN_STANDARD).unwrap();
        std["stazeno"] = "2099-01-01".into();
        let props = std["vlastnosti"].as_array_mut().unwrap();
        props.push(serde_json::json!({"n": "nová vlastnost", "t": "text"}));
        let new = props.len() - 1;
        for g in std["skupiny"].as_array_mut().unwrap() {
            for t in g["sablony"].as_array_mut().unwrap() {
                if t["k"] == "QQC001" && t.get("sf").is_none() {
                    t["iv"].as_array_mut().unwrap().push(new.into());
                }
            }
        }
        let p = preview(&std.to_string()).unwrap();
        assert!(p.newer);
        assert_eq!(p.untranslated, vec!["nová vlastnost".to_string()]);
        assert_eq!(p.changed, vec![class("QQC001").unwrap().title()]);
        assert!(preview("{}").is_err());
    }

    #[test]
    fn tables_read_and_refer_to_known_properties() {
        assert!(classes().len() > 90);
        assert!(prop_named("účinnosť [%]").is_some());
        assert!(source().starts_with("DSS stiahnutý"), "{}", source());
        for c in classes() {
            for i in c
                .props
                .iter()
                .chain(&c.permit)
                .chain(&c.build)
                .chain(&c.operate)
            {
                assert!(prop(*i).is_some(), "{} refers to property {i}", c.code);
            }
        }
        let w = class("NAB003").unwrap();
        assert_eq!(w.ifc_entity(), ("IfcWall", Some("PARTITIONING")));
        assert_eq!(class("ULM001").unwrap().ifc_entity(), ("IfcWall", None));
        assert_eq!(
            class("BFA002").unwrap().ifc_entity(),
            ("IfcFlowMeter", Some("WATERMETER"))
        );
    }

    /// Every catalogue item has a class of the standard, except those it
    /// has none for: a washing machine, hospital devices, and the cars and people that only
    /// give scale.
    #[test]
    fn every_catalogue_item_is_classified() {
        let mut none = vec![];
        for c in crate::catalogue::starters() {
            let t = &c.object;
            let code = object_class(&t.ifc.class, &t.ifc.predefined, &c.key);
            let k = c.key.to_ascii_lowercase();
            let exempt = k.contains("car")
                || k.contains("person")
                || k.contains("child")
                || k.contains("pracka")
                || t.ifc.predefined == "WASHINGMACHINE"
                || (k.contains("hosp-") && t.ifc.class == "IfcMedicalDevice");
            match code {
                Some(code) => assert!(
                    class(code).is_some(),
                    "{}: {code} is not in the table",
                    c.key
                ),
                None if exempt => {}
                None => none.push(format!("{} ({} {})", c.key, t.ifc.class, t.ifc.predefined)),
            }
        }
        assert!(none.is_empty(), "no class: {none:#?}");
    }

    #[test]
    fn fire_equipment_is_classified_with_its_data_sheet() {
        let mut doc = crate::Document::from_model(crate::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut ids = vec![];
        for key in ["starter/po/php-p6-ce-2", "starter/po/navijak-d25-cervinka"] {
            let c = crate::catalogue::starter(key).unwrap();
            let (tx, t) = crate::objects::add_to_model(doc.model(), &c);
            doc.commit(tx).unwrap();
            let e = crate::objects::instance(t, "F", level, glam::DVec2::new(1.0, 1.0), 0.0);
            ids.push(e.id);
            doc.commit(crate::Transaction::new("f").insert(e)).unwrap();
        }
        let m = doc.model();
        let cx = Ctx::new(m);
        let (c, props) = filled(m, &cx, m.get(ids[0]).unwrap()).unwrap();
        assert_eq!(c.code, "FMD002");
        let text = |props: &[Filled], name: &str| {
            props
                .iter()
                .find(|f| f.prop.name == name)
                .and_then(|f| f.value.clone())
                .map(|v| format!("{:?}", v.0))
                .unwrap_or_default()
        };
        assert!(text(&props, "hasiaca schopnosť").contains("34A 183B C"));
        assert!(text(&props, "druh hasiva").contains("prášok"));
        assert!(text(&props, "výška rukoväte nad podlahou").contains("0.53"));
        let (c, props) = filled(m, &cx, m.get(ids[1]).unwrap()).unwrap();
        assert_eq!(c.code, "RNA006");
        assert!(text(&props, "dĺžka hadice [m]").contains("30"));
        assert!(text(&props, "menovitý priemer hadice").contains("25"));
    }

    #[test]
    fn stages_pick_phases() {
        assert_eq!(phases_of_stage(Some("SZP")), vec![Phase::Permit]);
        assert_eq!(phases_of_stage(Some("VPP")), vec![Phase::Build]);
        assert_eq!(
            phases_of_stage(Some("SZP/PSP")),
            vec![Phase::Permit, Phase::Build]
        );
    }

    #[test]
    fn the_sample_house_is_classified() {
        let m = crate::sample::sample_house();
        let c = check(&m);
        assert!(c.classified > 10, "{c:?}");
        let wall = m
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Wall(_)))
            .unwrap();
        let (class, props) = filled(&m, &Ctx::new(&m), wall).unwrap();
        assert!(class.code == "ULM001" || class.code == "NAB003");
        if class.code == "ULM001" {
            assert!(props
                .iter()
                .any(|f| f.prop.name == "hrúbka" && f.value.is_some()));
        }
    }

    #[test]
    fn typed_values_and_classes_are_kept() {
        let mut d = DssData::default();
        let id = ElementId::new();
        d.of_mut(id).set_value("výrobca", "Wavin");
        d.of_mut(id).class = Some("XMC001".into());
        assert_eq!(d.of(id).unwrap().value("výrobca"), Some("Wavin"));
        d.of_mut(id).set_value("výrobca", "");
        assert_eq!(d.of(id).unwrap().value("výrobca"), None);
    }

    #[test]
    fn footings_columns_and_beams_fill_their_sizes() {
        use glam::DVec2;
        let mut m = crate::sample::sample_house();
        let level = m.levels().next().map(|(e, _)| e.id).unwrap();
        let strip = crate::Element::new(
            "Pás",
            ElementKind::Footing(crate::footing::Footing::strip(
                level,
                DVec2::new(0.0, -5.0),
                DVec2::new(4.0, -5.0),
            )),
        );
        let pad = crate::Element::new(
            "Pätka",
            ElementKind::Footing(crate::footing::Footing::pad(level, DVec2::new(10.0, -5.0))),
        );
        let col = crate::Element::new(
            "Stĺp",
            ElementKind::Column(crate::Column::new(
                level,
                DVec2::new(10.0, -5.0),
                crate::Profile::Rectangle {
                    width: 0.3,
                    depth: 0.4,
                },
            )),
        );
        let ids = [strip.id, pad.id, col.id];
        crate::Transaction::new("t")
            .insert(strip)
            .insert(pad)
            .insert(col)
            .apply(&mut m)
            .unwrap();
        let cx = Ctx::new(&m);
        let num = |id, name: &str| -> f64 {
            let (_, props) = filled(&m, &cx, m.get(id).unwrap()).unwrap();
            match props
                .iter()
                .find(|f| f.prop.name == name)
                .and_then(|f| f.value.clone())
            {
                Some((Value::Num(n), _)) => n,
                v => panic!("{name}: {v:?}"),
            }
        };
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} != {b}");
        near(num(ids[0], "šírka"), 0.6);
        near(num(ids[0], "výška"), 0.3);
        near(num(ids[0], "plocha prierezu"), 0.18);
        near(num(ids[1], "šírka"), 1.2);
        near(num(ids[1], "dĺžka"), 1.2);
        near(num(ids[1], "hrúbka"), 400.0); // in mm, as hrúbka is
        near(num(ids[1], "obvod"), 4800.0);
        near(num(ids[2], "plocha prierezu"), 0.12);
        near(num(ids[2], "šírka"), 0.3);
        near(num(ids[2], "obvod"), 1400.0);
    }

    #[test]
    fn windows_and_doors_fill_leaves_passage_and_fire() {
        let mut m = crate::sample::sample_house();
        let pick = |m: &Model, k: crate::OpeningKind| {
            m.iter()
                .find(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == k))
                .map(|e| e.id)
                .unwrap()
        };
        let win = pick(&m, crate::OpeningKind::Window);
        let door = pick(&m, crate::OpeningKind::Door);
        let before = m.get(door).unwrap().clone();
        let mut d = before.clone();
        if let ElementKind::Opening(o) = &mut d.kind {
            let mut spec = crate::joinery::DoorSpec::fitting(
                crate::joinery::DoorFrame::Steel,
                o.width,
                o.height,
            );
            spec.fire = Some(crate::joinery::FireDoor::default());
            crate::joinery::apply_door(o, spec);
        }
        crate::Transaction::new("t")
            .replace(before, d)
            .apply(&mut m)
            .unwrap();
        let cx = Ctx::new(&m);
        let val = |id, name: &str| {
            let (_, props) = filled(&m, &cx, m.get(id).unwrap()).unwrap();
            props
                .iter()
                .find(|f| f.prop.name == name)
                .and_then(|f| f.value.clone())
                .map(|(v, _)| v)
        };
        assert!(matches!(val(win, "počet krídel"), Some(Value::Int(_))));
        assert!(matches!(val(win, "typ otvárania"), Some(Value::Text(_))));
        assert!(matches!(val(door, "priechodná šírka"), Some(Value::Num(w)) if w > 0.0));
        assert!(matches!(val(door, "priechodná výška"), Some(Value::Num(h)) if h > 1000.0));
        assert!(matches!(
            val(door, "šírka aktívneho krídla"),
            Some(Value::Num(_))
        ));
        assert_eq!(val(door, "počet krídel"), Some(Value::Int(1)));
        assert_eq!(
            val(door, "požiarna odolnosť – navrhnutá – kritérium"),
            Some(Value::Text("EW".into()))
        );
        assert_eq!(
            val(door, "požiarna odolnosť – navrhnutá – čas"),
            Some(Value::Text("30".into()))
        );
        assert_eq!(val(door, "samozatvárač"), Some(Value::Bool(true)));
        assert_eq!(val(door, "dymotesnosť"), Some(Value::Bool(false)));
        // a window as drawn has its maker's values
        let mut w = m.get(win).unwrap().clone();
        if let ElementKind::Opening(o) = &mut w.kind {
            o.performance = crate::joinery::default_window_performance();
        }
        let before = m.get(win).unwrap().clone();
        crate::Transaction::new("w")
            .replace(before, w)
            .apply(&mut m)
            .unwrap();
        let cx = Ctx::new(&m);
        let val = |id, name: &str| {
            let (_, props) = filled(&m, &cx, m.get(id).unwrap()).unwrap();
            props
                .iter()
                .find(|f| f.prop.name == name)
                .and_then(|f| f.value.clone())
                .map(|(v, _)| v)
        };
        assert_eq!(
            val(win, "súčiniteľ prechodu tepla – navrhnutý"),
            Some(Value::Num(0.6))
        );
        // what the maker does not give stays missing
        assert_eq!(val(win, "solárny faktor"), None);
        // the default window meets the 0,60 asked for; REHAU's best does not
        let p = crate::joinery::default_window_performance().unwrap();
        assert_eq!(crate::joinery::over_requirement(&p, false), None);
        let rehau = crate::joinery::preset("REHAU ARTEVO max, trojsklo").unwrap();
        assert_eq!(rehau.g, Some(0.53));
        assert_eq!(crate::joinery::over_requirement(&rehau, false), Some(0.6));
    }

    #[test]
    fn an_older_projects_windows_get_their_makers_values_and_fixed_panes_ask_no_leaf() {
        let mut m = crate::sample::sample_house();
        // as an older project: no values on any window or door
        let mut tx = crate::Transaction::new("old");
        for e in m.iter() {
            if let ElementKind::Opening(o) = &e.kind {
                if o.performance.is_some() {
                    let mut a = e.clone();
                    if let ElementKind::Opening(x) = &mut a.kind {
                        x.performance = None;
                    }
                    tx = tx.replace(e.clone(), a);
                }
            }
        }
        tx.apply(&mut m).unwrap();
        let door = m
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == crate::OpeningKind::Door))
            .unwrap()
            .clone();
        let ElementKind::Opening(d) = &door.kind else {
            unreachable!()
        };
        let outer = std::collections::HashSet::from([d.host]);
        let pairs = crate::joinery::fill_missing_performance(&m, &outer);
        assert!(!pairs.is_empty());
        let mut tx = crate::Transaction::new("fill");
        for (b, a) in pairs {
            tx = tx.replace(b, a);
        }
        tx.apply(&mut m).unwrap();
        // done once: nothing more to fill
        assert!(crate::joinery::fill_missing_performance(&m, &outer).is_empty());
        let cx = Ctx::new(&m);
        let val = |id, name: &str| {
            let (_, props) = filled(&m, &cx, m.get(id).unwrap()).unwrap();
            props
                .iter()
                .find(|f| f.prop.name == name)
                .and_then(|f| f.value.clone())
        };
        let win = m
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == crate::OpeningKind::Window && o.division.is_none() && o.frame.panes_across * o.frame.panes_up >= 1))
            .unwrap()
            .id;
        assert_eq!(
            val(win, "súčiniteľ prechodu tepla – navrhnutý"),
            Some((Value::Num(0.6), Source::Model))
        );
        assert!(matches!(
            val(door.id, "súčiniteľ prechodu tepla – navrhnutý"),
            Some((Value::Num(_), Source::Model))
        ));
        // a fixed window: no active leaf, no fire closure, nothing missing
        assert!(matches!(
            val(win, "šírka aktívneho krídla"),
            Some((_, Source::NotApplicable))
        ));
        for name in FIRE_CLOSURE {
            assert!(
                matches!(val(win, name), Some((_, Source::NotApplicable))),
                "{name}"
            );
        }
    }
}

#[cfg(test)]
mod coverage {
    use super::*;

    /// Every classifiable element of the sample houses gets a DSS class,
    /// but those the standard has none for (George 2026-12-03: every new
    /// kind of element must be classified).
    #[test]
    fn every_classifiable_element_of_the_samples_has_a_class() {
        for m in [
            crate::sample::sample_house(),
            crate::sample::layered_house(),
            crate::sample::typed_house(),
            crate::sample::furnished_house(),
        ] {
            let c = check(&m);
            let left: Vec<String> = c
                .unclassified
                .iter()
                .filter_map(|id| m.get(*id))
                .map(|e| format!("{} ({:?})", e.name, std::mem::discriminant(&e.kind)))
                .collect();
            assert!(left.is_empty(), "no DSS class: {left:?}");
            assert!(c.classified > 0);
        }
    }

    /// The fence is fencing; each gate in it a gate, all the standard
    /// asks of it known.
    #[test]
    fn a_fence_with_its_gates_is_fencing() {
        use crate::fence::{Fence, Gate, GateKind};
        let mut m = crate::sample::sample_house();
        let level = m.levels().next().unwrap().0.id;
        let path = crate::drawpath::DrawnPath::open(
            vec![glam::DVec2::ZERO, glam::DVec2::new(20.0, 0.0)],
            vec![0.0],
        );
        let mut f = Fence::new(level, path);
        f.gates
            .push(Gate::new(glam::DVec2::new(5.0, 0.0), GateKind::Wicket));
        f.gates
            .push(Gate::new(glam::DVec2::new(12.0, 0.0), GateKind::Double));
        let fence = f.clone();
        let e = crate::Element::new("F", ElementKind::Fence(Box::new(f)));
        crate::Transaction::new("f")
            .insert(e.clone())
            .apply(&mut m)
            .unwrap();
        let (class, props) = filled(&m, &Ctx::new(&m), &e).unwrap();
        assert_eq!(class.code, "RUA002");
        let length = props.iter().find(|p| p.prop.name == "dĺžka").unwrap();
        let length = length.value.as_ref().unwrap().0.shown(length.prop);
        assert!(length.starts_with("20 "), "{length}");
        let gates = fence_gates(&m, &[Phase::Permit, Phase::Build], &fence);
        assert_eq!(gates.len(), 2);
        for g in &gates {
            assert_eq!(g.class.code, "QQF001");
            assert!(g.props.iter().any(|p| p.required));
            assert!(g.props.iter().all(|p| !p.required || p.value.is_some()));
        }
        let of = |g: &FencedGate, name: &str| {
            let p = g.props.iter().find(|p| p.prop.name == name).unwrap();
            p.value.as_ref().unwrap().0.shown(p.prop)
        };
        assert!(of(&gates[1], "počet krídel").starts_with('2'));
        assert_eq!(
            of(&gates[0], "šírka"),
            of(&gates[0], "šírka aktívneho krídla")
        );
    }

    /// Every code the program gives is a class of the table (a cesspit's
    /// was not, and cesspits stood without a class: George 2026-12-25).
    #[test]
    fn every_code_given_is_in_the_table() {
        let source = include_str!("mod.rs");
        let source = &source[..source.find("#[cfg(test)]").unwrap()];
        let mut seen = 0;
        for word in source.split('"') {
            let letters = word.chars().take_while(|c| c.is_ascii_uppercase()).count();
            let digits = &word[letters..];
            let is_code = (letters == 2 && digits.len() == 2 || letters == 3 && digits.len() >= 2)
                && digits.len() <= 3
                && digits.chars().all(|c| c.is_ascii_digit());
            if is_code {
                seen += 1;
                assert!(class(word).is_some(), "{word} is not in the table");
            }
        }
        assert!(seen > 150, "{seen}");
    }

    #[test]
    fn every_valve_and_system_has_a_class() {
        for v in crate::mep::VALVE_KINDS {
            assert!(valve_class(v.code, false, "").is_some(), "{}", v.code);
        }
        for s in crate::mep::SYSTEMS {
            assert!(system_class(s.code).is_some(), "{}", s.code);
        }
        assert_eq!(system_class("VZC").unwrap().code, "JJ02");
        assert_eq!(system_class("VZE").unwrap().code, "JJ03");
        assert_eq!(valve_class("uzaver", true, ""), Some("RNB001"));
        assert_eq!(
            valve_class("ventilator", false, "TD-350/125 SILENT"),
            Some("GQB003")
        );
    }

    #[test]
    fn rooms_are_classed_by_the_standards_examples() {
        use crate::roomtype::RoomType;
        for (name, occupancy, code) in [
            ("Zádverie", "", "EAA01"),
            ("Chodba", "", "EAC01"),
            ("Komora", "Pantry, storeroom", "CBA01"),
            ("Špajza", "", "CAG01"),
            ("Technická miestnosť", "", "DAD01"),
            ("Kotolňa", "", "DAD01"),
            ("Strojovňa výťahu", "", "DAC01"),
            ("Izba", "", "AAA01"),
            ("Obývacia izba", "", "AAB01"),
            ("Terasa pri obývacej izbe", "", "AAD01"),
            ("Balkón", "", "AAB02"),
            ("Bezbariérové WC", "", "ABB02"),
            ("Ordinácia", "", "BAJ06"),
            ("Dielňa", "", "BBB01"),
            ("Workshop", "", "BBB01"),
            ("Upratovacia komora", "", "CBB01"),
        ] {
            let rt = RoomType::of(occupancy, name);
            assert_eq!(room_class(rt, name, occupancy, false), Some(code), "{name}");
        }
        let t = room_class(RoomType::Other, "Terasa", "", true);
        assert_eq!(t, Some("AAB02"));
    }

    /// A heat recovery unit was taken for a heat pump, a retention tank
    /// for a soakaway, the boards round a beam for beams.
    #[test]
    fn what_was_classed_wrong_is_right() {
        let c = |a, b, k| object_class(a, b, k);
        assert_eq!(
            c("IfcUnitaryEquipment", "AIRHANDLER", "vzt/duplex/170"),
            Some("GQB010")
        );
        assert_eq!(
            c("IfcUnitaryEquipment", "SPLITSYSTEM", "heat-tcvonk-9"),
            Some("EGA002")
        );
        assert_eq!(c("IfcTank", "STORAGE", "site-retention-60"), Some("CMA005"));
        assert_eq!(c("IfcTank", "STORAGE", "site-cesspit-20"), Some("CMA002"));
        assert_eq!(body_class("IfcChimney"), Some("WPA002"));
        assert_eq!(body_class("IfcCovering"), Some("NCB001"));
        use crate::framing::Role;
        assert_eq!(role_class(Role::Truss), "ULE001");
        assert_eq!(role_class(Role::TieRod), "ULF001");
        assert_eq!(role_class(Role::Post), "ULD001");
    }

    #[test]
    fn the_building_is_classed_by_its_kind() {
        let mut m = crate::sample::sample_house();
        let d = DssData::default();
        assert_eq!(building_class(&m, &d).unwrap().code, "AA01");
        let mut set = |kind: &str| {
            let mut p = m.project_info().map(|(_, p)| p.clone()).unwrap_or_default();
            p.building_kind = kind.into();
            let id = m.project_info().map(|(id, _)| id);
            let tx = Transaction::new("kind");
            let tx = match id {
                Some(id) => {
                    let mut e = m.get(id).unwrap().clone();
                    e.kind = ElementKind::Project(p);
                    let before = m.get(id).unwrap().clone();
                    tx.replace(before, e)
                }
                None => tx.insert(crate::Element::new("P", ElementKind::Project(p))),
            };
            tx.apply(&mut m).unwrap();
            building_class(&m, &d).map(|c| c.code)
        };
        assert_eq!(set("1112 – Dvojbytové budovy"), Some("AB01"));
        assert_eq!(set("1113 – Trojbytové budovy"), Some("AC00"));
        assert_eq!(set("1120 – Viacbytové budovy"), Some("AC00"));
        assert_eq!(set("1250 – Budovy pre výchovu a vzdelávanie"), Some("DB00"));
        assert_eq!(set("1260 – Budovy pre zdravotníctvo"), Some("BA00"));
        assert_eq!(
            set("1312 – Budovy spracovateľského priemyslu"),
            Some("NC01")
        );
        // a church, never the garage it was before
        assert_eq!(set("1242 – Budovy pre cirkev"), None);
        assert_eq!(set("1121 – Dvojbytové budovy"), None);
        assert_eq!(set("1220 – Budovy pre administratívu"), Some("CA00"));
        assert_eq!(set("1272 – Budovy pre rekreáciu"), None);
    }
}
