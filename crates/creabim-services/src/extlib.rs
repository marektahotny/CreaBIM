//! The external library of elements (George 2026-12-05): the items a
//! project draws with (types of pipe with their fittings first; fixtures,
//! devices and systems in later stages) read from a folder the program
//! checks when it starts, as it reads the norms' tables, so that a new
//! item is a new file and not a change of the program.
//!
//! The program keeps its own items built in: the library adds to them and
//! may replace one by its code (`HERZ`, `PPR`...), never takes one away,
//! so a project drawn with the built-in items opens and calculates as it
//! did. A file is only data: it is read, checked and taken whole or left
//! out with its reason; nothing in it is run and nothing is unpacked to
//! the disk.
//!
//! A library folder holds a folder per category (`potrubia\HERZ.json`),
//! one item per file (or a list of items), and any number of `.zip`
//! packs holding the same folders. Packs are read first, then the loose
//! files, each in name order, the folders in the order given: a later
//! item with the same code wins. A folder `vzor` (the built-in items
//! written out as a pattern) is never read.

use serde::de::DeserializeOwned;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The category of the types of pipe and duct, and its folder.
pub const PIPE_TYPES: &str = "potrubia";

/// The category of the objects (fixtures, furniture, devices), and its
/// folder: each file an object of the catalogue (`CatalogueObject`).
pub const OBJECTS: &str = "objekty";

/// The category of the circulating pumps and pump groups, and its folder
/// (`crate::circpump`).
pub const PUMPS: &str = "cerpadla";

/// The category of the extract fans with their curves (`crate::extractfans`).
pub const FANS: &str = "ventilatory";

/// The category of the extract valves with their losses and noise.
pub const AIR_VALVES: &str = "ventily-vzt";

/// The category of the outlets to the outdoors (roof outlets, caps,
/// louvres).
pub const AIR_OUTLETS: &str = "vyustenia";

/// The category of the valves with their kv and presettings
/// (`crate::herzvalves`): HERZ's built in, other makers' from the library.
pub const VALVES: &str = "armatury";

/// The category of the templates of systems (code, name, kind of
/// calculation, colour, line, pipe, height, fall):
/// `creabim_core::mep::SystemDef`.
pub const SYSTEMS: &str = "systemy";

/// The category of the ranges of panel radiators (outputs by type, height
/// and length): `creabim_core::catalogue::radiators::Range`.
pub const RADIATORS: &str = "radiatory";

/// The folder the built-in items are written out to as a pattern; it is
/// not read, so a pattern saved once never holds back a later correction.
pub const PATTERN: &str = "vzor";

/// The most one file may hold, bytes.
pub const MAX_FILE: u64 = 8 << 20;
/// The most a pack may hold unpacked, bytes.
pub const MAX_PACK: u64 = 64 << 20;
/// The most entries a pack may have.
pub const MAX_PACK_ENTRIES: usize = 2000;

/// What became of an item of the library.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// A new item, added after the built-in ones.
    Added,
    /// It replaces the built-in item with its code.
    Replaced,
    /// The same as the built-in item: nothing changes.
    Same,
    /// Left out, with the reason.
    Rejected(String),
}

/// One item (or one file that could not be read) and what became of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub category: String,
    /// The item's code; empty for a file not read at all.
    pub id: String,
    /// The file it came from: its path, a pack's entry as `pack.zip › path`.
    pub from: String,
    pub outcome: Outcome,
}

static DIRS: OnceLock<Vec<PathBuf>> = OnceLock::new();
static NOTES: Mutex<Vec<Note>> = Mutex::new(Vec::new());

/// Set the library folders, once, before any item is first used (the
/// program does it as it starts). Returns false when they were set already.
pub fn set_dirs(dirs: Vec<PathBuf>) -> bool {
    DIRS.set(dirs).is_ok()
}

/// The library folders: those set, else those of the environment variable
/// `CREABIM_LIBRARY` (a list of paths as the system writes one), else none.
pub fn dirs() -> &'static [PathBuf] {
    DIRS.get_or_init(|| {
        std::env::var_os("CREABIM_LIBRARY")
            .map(|v| {
                std::env::split_paths(&v)
                    .filter(|p| !p.as_os_str().is_empty())
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// What the library did so far, in the order read.
pub fn notes() -> Vec<Note> {
    NOTES.lock().map(|n| n.clone()).unwrap_or_default()
}

/// Keep `more` among the library's notes.
pub fn record(more: Vec<Note>) {
    if let Ok(mut n) = NOTES.lock() {
        n.extend(more);
    }
}

/// A file of a category, as text.
#[derive(Clone, Debug)]
pub struct Entry {
    pub from: String,
    pub text: String,
}

/// Every file of `category` in `dir`: the packs' first, then the loose
/// ones, each in name order; with a note for each file that could not be
/// read.
pub fn read_dir(dir: &Path, category: &str) -> (Vec<Entry>, Vec<Note>) {
    let mut entries = vec![];
    let mut notes = vec![];
    let bad = |from: String, why: String| Note {
        category: category.to_string(),
        id: String::new(),
        from,
        outcome: Outcome::Rejected(why),
    };
    let mut packs: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && has_ext(p, "zip"))
        .collect();
    packs.sort();
    for pack in packs {
        match read_pack(&pack, category) {
            Ok(found) => entries.extend(found),
            Err(why) => notes.push(bad(pack.display().to_string(), why)),
        }
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir.join(category))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && has_ext(p, "json"))
        .collect();
    files.sort();
    for f in files {
        let from = f.display().to_string();
        match read_file(&f) {
            Ok(text) => entries.push(Entry { from, text }),
            Err(why) => notes.push(bad(from, why)),
        }
    }
    (entries, notes)
}

fn has_ext(p: &Path, ext: &str) -> bool {
    p.extension()
        .and_then(|x| x.to_str())
        .is_some_and(|x| x.eq_ignore_ascii_case(ext))
}

/// A file as text, if it is no larger than [`MAX_FILE`] and is UTF-8.
fn read_file(path: &Path) -> Result<String, String> {
    let len = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if len > MAX_FILE {
        return Err(format!("the file is larger than {} MB", MAX_FILE >> 20));
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|_| "the file is not UTF-8 text".to_string())
}

/// The `.json` entries of a pack in `category/` (at its top or under one
/// folder, as a packed library folder has them), in name order; entries
/// whose path leaves the pack are skipped. Read in memory, never unpacked.
fn read_pack(path: &Path, category: &str) -> Result<Vec<Entry>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip =
        zip::ZipArchive::new(file).map_err(|e| format!("the file is not a zip pack: {e}"))?;
    if zip.len() > MAX_PACK_ENTRIES {
        return Err(format!("the pack has more than {MAX_PACK_ENTRIES} entries"));
    }
    let pack = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut found = vec![];
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).map_err(|e| e.to_string())?;
        if !e.is_file() {
            continue;
        }
        // a path inside the pack only (no "..", no root)
        let Some(inner) = e.enclosed_name() else {
            continue;
        };
        let parts: Vec<String> = inner
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        let in_category = match parts.as_slice() {
            [c, _] => c == category,
            [_, c, _] => c == category,
            _ => false,
        };
        if !in_category || !has_ext(&inner, "json") {
            continue;
        }
        let from = format!("{pack} › {}", parts.join("/"));
        if e.size() > MAX_FILE {
            return Err(format!(
                "{from}: the file is larger than {} MB",
                MAX_FILE >> 20
            ));
        }
        total += e.size();
        if total > MAX_PACK {
            return Err(format!(
                "the pack holds more than {} MB unpacked",
                MAX_PACK >> 20
            ));
        }
        // the size a pack states is not trusted: read no more than it
        let mut bytes = vec![];
        (&mut e)
            .take(MAX_FILE + 1)
            .read_to_end(&mut bytes)
            .map_err(|err| format!("{from}: {err}"))?;
        if bytes.len() as u64 > e.size() || bytes.len() as u64 > MAX_FILE {
            return Err(format!("{from}: the file holds more than the pack states"));
        }
        let text =
            String::from_utf8(bytes).map_err(|_| format!("{from}: the file is not UTF-8 text"))?;
        found.push((parts.join("/"), Entry { from, text }));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found.into_iter().map(|(_, e)| e).collect())
}

/// One item or a list of them, from a file's text.
pub fn parse<T: DeserializeOwned>(text: &str) -> Result<Vec<T>, String> {
    let text = text.trim_start_matches('\u{feff}');
    let why = |e: serde_json::Error| {
        // the place first, in words a translation can take whole
        let detail = e.to_string();
        let detail = detail
            .split(" at line ")
            .next()
            .unwrap_or(&detail)
            .to_string();
        format!(
            "the file is not valid JSON at line {}, column {}: {detail}",
            e.line(),
            e.column()
        )
    };
    if text.trim_start().starts_with('[') {
        serde_json::from_str::<Vec<T>>(text).map_err(why)
    } else {
        serde_json::from_str::<T>(text)
            .map(|t| vec![t])
            .map_err(why)
    }
}

/// Every item of `category` in the library folders that reads and passes
/// `check`, with the file it came from, a later one of the same code
/// in place of an earlier; and the notes of the files and items left out.
pub fn load<T: DeserializeOwned>(
    category: &str,
    dirs: &[PathBuf],
    check: impl Fn(&T) -> Result<(), String>,
    id: impl Fn(&T) -> &str,
) -> (Vec<(T, String)>, Vec<Note>) {
    let mut items: Vec<(T, String)> = vec![];
    let mut notes = vec![];
    for dir in dirs {
        let (entries, bad) = read_dir(dir, category);
        notes.extend(bad);
        for e in entries {
            match parse::<T>(&e.text) {
                Err(why) => notes.push(Note {
                    category: category.to_string(),
                    id: String::new(),
                    from: e.from.clone(),
                    outcome: Outcome::Rejected(why),
                }),
                Ok(list) => {
                    for t in list {
                        if let Err(why) = check(&t) {
                            notes.push(Note {
                                category: category.to_string(),
                                id: id(&t).to_string(),
                                from: e.from.clone(),
                                outcome: Outcome::Rejected(why),
                            });
                            continue;
                        }
                        let code = id(&t).to_string();
                        match items.iter().position(|(x, _)| id(x) == code) {
                            Some(i) => items[i] = (t, e.from.clone()),
                            None => items.push((t, e.from.clone())),
                        }
                    }
                }
            }
        }
    }
    (items, notes)
}

/// The prefix of the keys of the library's own objects.
pub const OBJECT_PREFIX: &str = "kniznica/";

/// The objects of the catalogue: the built-in ones with the library's
/// laid over them (see [`merge_objects`]); none when the library changes
/// nothing. Given to the catalogue as the program starts
/// (`creabim_core::catalogue::set_library`).
pub fn library_objects() -> Option<Vec<creabim_core::objects::CatalogueObject>> {
    use creabim_core::objects::CatalogueObject;
    let dirs = dirs();
    if dirs.is_empty() {
        return None;
    }
    let (found, mut notes) = load(
        OBJECTS,
        dirs,
        |c: &CatalogueObject| {
            c.check_library()?;
            let code = c.key.rsplit('/').next().unwrap_or(&c.key);
            check_code_len(code, 80)
        },
        |c: &CatalogueObject| &c.key,
    );
    let built_in = creabim_core::catalogue::built_in_starters();
    let (merged, more) = merge_objects(built_in, found);
    notes.extend(more);
    record(notes);
    merged
}

/// The built-in objects with the library's laid over them, and a note for
/// each: a `starter/…` key replaces that built-in object where it keeps
/// what it is and its connections, any other key is added under
/// `kniznica/`. None when nothing changes.
pub fn merge_objects(
    built_in: &[creabim_core::objects::CatalogueObject],
    found: Vec<(creabim_core::objects::CatalogueObject, String)>,
) -> (
    Option<Vec<creabim_core::objects::CatalogueObject>>,
    Vec<Note>,
) {
    let mut out = built_in.to_vec();
    let mut notes = vec![];
    let mut changed = false;
    for (mut c, from) in found {
        let built = built_in.iter().any(|b| b.key == c.key);
        if !built && !c.key.starts_with("starter/") && !c.key.starts_with(OBJECT_PREFIX) {
            let code = c.key.rsplit('/').next().unwrap_or(&c.key).to_string();
            c.key = format!("{OBJECT_PREFIX}{code}");
        }
        let outcome = match built_in.iter().position(|b| b.key == c.key) {
            None if c.key.starts_with("starter/") => {
                Outcome::Rejected(format!("no built-in object has the key {}", c.key))
            }
            None => {
                match out.iter().position(|x| x.key == c.key) {
                    Some(i) => out[i] = c.clone(),
                    None => out.push(c.clone()),
                }
                changed = true;
                Outcome::Added
            }
            Some(i) => {
                // the same shape and data whatever source it names
                let mut same = c.clone();
                same.source = built_in[i].source.clone();
                if same == built_in[i] {
                    Outcome::Same
                } else {
                    match c.keeps(&built_in[i]) {
                        Err(why) => Outcome::Rejected(why),
                        Ok(()) => {
                            out[i] = c.clone();
                            changed = true;
                            Outcome::Replaced
                        }
                    }
                }
            }
        };
        notes.push(Note {
            category: OBJECTS.to_string(),
            id: c.key.clone(),
            from,
            outcome,
        });
    }
    (changed.then_some(out), notes)
}

/// Write the built-in objects into `dir` as the library holds them
/// (`objekty/<name>.json`, one object a file, without indentation: their
/// shapes are long lists of points), as a pattern. Returns how many.
pub fn write_object_pattern(dir: &Path) -> std::io::Result<usize> {
    let out = dir.join(OBJECTS);
    std::fs::create_dir_all(&out)?;
    let all = creabim_core::catalogue::built_in_starters();
    for c in all {
        let name = c.key.rsplit('/').next().unwrap_or("object");
        let mut c = c.clone();
        if c.source.is_empty() {
            c.source = "CreaBIM (vstavaný objekt)".into();
        }
        let text = serde_json::to_string(&c).map_err(std::io::Error::other)?;
        std::fs::write(out.join(format!("{name}.json")), text)?;
    }
    Ok(all.len())
}

/// `v` without the members that are not given (null, an empty list,
/// false), for a pattern written out: they read back as their defaults.
pub fn strip_unset(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(m) => {
            m.retain(|_, x| {
                !(x.is_null()
                    || x.as_array().is_some_and(|a| a.is_empty())
                    || x.as_bool() == Some(false))
            });
            m.values_mut().for_each(strip_unset);
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(strip_unset),
        _ => {}
    }
}

/// A code fit for a file name and a calculation: 1 to 32 letters, digits,
/// `-` or `_`.
pub fn check_code(id: &str) -> Result<(), String> {
    check_code_len(id, 32)
}

/// A code of 1 to `max` letters, digits, `-` or `_`.
pub fn check_code_len(id: &str, max: usize) -> Result<(), String> {
    if id.is_empty() || id.chars().count() > max {
        return Err(format!("the code must have 1 to {max} characters"));
    }
    if !id
        .chars()
        .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!(
            "the code \"{id}\" may hold only letters, digits, - and _"
        ));
    }
    Ok(())
}

/// A number that is a real length, size or value: finite, not below
/// `min`, not above `max`.
pub fn check_number(what: &str, v: f64, min: f64, max: f64) -> Result<(), String> {
    if !v.is_finite() || v < min || v > max {
        return Err(format!(
            "the value {what} = {v} is outside the range {min} … {max}"
        ));
    }
    Ok(())
}

/// A kind of device the program keeps in a table of its own (pumps, fans,
/// valves): the library adds to the table and may replace an item by its
/// code where the new one keeps what a drawn project relies on.
pub trait Device: Clone + PartialEq + 'static {
    /// The item as a library file holds it.
    type File: DeserializeOwned + serde::Serialize;
    fn code(&self) -> &str;
    /// The item of a file, checked: whole, sound, with its source.
    fn from_file(f: Self::File) -> Result<Self, String>;
    /// The item as a file holds it, for the pattern.
    fn to_file(&self) -> Self::File;
    /// Whether this item may stand in place of the built-in `old`.
    fn keeps(&self, old: &Self) -> Result<(), String>;
    /// The same item whatever source it names.
    fn same(&self, old: &Self) -> bool;
}

/// The items of `T`: the built-in ones with the library's laid over them,
/// the built-in table itself when the library has none. Read once, by
/// the caller's `OnceLock`.
pub fn devices<T: Device>(category: &str, built_in: &'static [T]) -> &'static [T] {
    let dirs = dirs();
    if dirs.is_empty() {
        return built_in;
    }
    let (found, mut notes) = load_devices::<T>(category, dirs);
    if found.is_empty() {
        record(notes);
        return built_in;
    }
    let (merged, more) = merge_devices(category, built_in, found);
    notes.extend(more);
    record(notes);
    match merged {
        Some(m) => Box::leak(m.into_boxed_slice()),
        None => built_in,
    }
}

/// The items of `T` in `dirs`, checked, with a note for each left out.
pub fn load_devices<T: Device>(category: &str, dirs: &[PathBuf]) -> (Vec<(T, String)>, Vec<Note>) {
    let mut items: Vec<(T, String)> = vec![];
    let mut notes = vec![];
    for dir in dirs {
        let (entries, bad) = read_dir(dir, category);
        notes.extend(bad);
        for e in entries {
            let reject = |id: String, why: String| Note {
                category: category.to_string(),
                id,
                from: e.from.clone(),
                outcome: Outcome::Rejected(why),
            };
            let list = match parse::<serde_json::Value>(&e.text) {
                Err(why) => {
                    notes.push(reject(String::new(), why));
                    continue;
                }
                Ok(list) => list,
            };
            for v in list {
                let id = v
                    .get("id")
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string();
                let t = serde_json::from_value::<T::File>(v)
                    .map_err(|e| format!("the item does not fit its category: {e}"))
                    .and_then(T::from_file);
                match t {
                    Err(why) => notes.push(reject(id, why)),
                    Ok(t) => match items.iter().position(|(x, _)| x.code() == t.code()) {
                        Some(i) => items[i] = (t, e.from.clone()),
                        None => items.push((t, e.from.clone())),
                    },
                }
            }
        }
    }
    (items, notes)
}

/// The built-in items with the library's laid over them, and a note for
/// each library item; none when nothing changes. A new code is added
/// after the built-in items, so a calculation that takes the first item
/// that fits takes the same built-in one as before wherever one fits.
pub fn merge_devices<T: Device>(
    category: &str,
    built_in: &[T],
    found: Vec<(T, String)>,
) -> (Option<Vec<T>>, Vec<Note>) {
    let mut out = built_in.to_vec();
    let mut notes = vec![];
    let mut changed = false;
    for (t, from) in found {
        let outcome = match built_in.iter().position(|b| b.code() == t.code()) {
            None => {
                out.push(t.clone());
                changed = true;
                Outcome::Added
            }
            Some(i) if t.same(&built_in[i]) => Outcome::Same,
            Some(i) => match t.keeps(&built_in[i]) {
                Err(why) => Outcome::Rejected(why),
                Ok(()) => {
                    out[i] = t.clone();
                    changed = true;
                    Outcome::Replaced
                }
            },
        };
        notes.push(Note {
            category: category.to_string(),
            id: t.code().to_string(),
            from,
            outcome,
        });
    }
    (changed.then_some(out), notes)
}

/// Write the built-in items of `T` into `dir` as the library holds them
/// (`<category>/<code>.json`), as a pattern. Returns how many.
pub fn write_device_pattern<T: Device>(
    category: &str,
    dir: &Path,
    built_in: &[T],
) -> std::io::Result<usize> {
    let out = dir.join(category);
    std::fs::create_dir_all(&out)?;
    for t in built_in {
        let mut v = serde_json::to_value(t.to_file()).map_err(std::io::Error::other)?;
        strip_unset(&mut v);
        let text = serde_json::to_string_pretty(&v).map_err(std::io::Error::other)?;
        std::fs::write(
            out.join(format!("{}.json", t.code())),
            numbers_on_a_line(&text),
        )?;
    }
    Ok(built_in.len())
}

impl Device for creabim_core::catalogue::radiators::Range {
    type File = Self;

    fn code(&self) -> &str {
        &self.id
    }

    fn from_file(f: Self) -> Result<Self, String> {
        f.check_library()?;
        Ok(f)
    }

    fn to_file(&self) -> Self {
        self.clone()
    }

    fn keeps(&self, old: &Self) -> Result<(), String> {
        creabim_core::catalogue::radiators::Range::keeps(self, old)
    }

    fn same(&self, old: &Self) -> bool {
        let mut a = self.clone();
        a.source = old.source.clone();
        a == *old
    }
}

/// A system as the element library holds it (`systemy/<code>.json`): a
/// template over a kind of calculation the program has.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemFile {
    /// How drawings label it ("SV", "TV2").
    pub code: String,
    pub name: String,
    /// The kind of calculation: ColdWater, HotWater, Circulation,
    /// Sanitary, Storm, FireWater, Gas, HeatingSupply, HeatingReturn,
    /// CoolingSupply, CoolingReturn, MedGas, Flue, AirSupply, AirExhaust,
    /// Refrigerant, Other.
    pub kind: creabim_core::mep::SystemKind,
    /// Its colour in drawings, "#RRGGBB".
    pub color: String,
    /// The pipe type a new pipe takes (a code of `potrubia`).
    pub pipe_type: String,
    /// Its size a new pipe takes, as the type names it, mm.
    pub nominal_mm: f64,
    /// Height of the axis above the floor, m.
    pub height: f64,
    /// Fall, %.
    #[serde(default)]
    pub slope_pct: f64,
    /// Drawn dashed.
    #[serde(default)]
    pub dashed: bool,
    pub source: String,
}

impl Device for creabim_core::mep::SystemDef {
    type File = SystemFile;

    fn code(&self) -> &str {
        self.code
    }

    fn from_file(f: SystemFile) -> Result<Self, String> {
        check_code_len(&f.code, 12)?;
        check_text("name", &f.name, true, 200)?;
        check_source(&f.source)?;
        let hex = f.color.strip_prefix('#').unwrap_or("");
        let color = match (hex.len(), u32::from_str_radix(hex, 16)) {
            (6, Ok(c)) => c,
            _ => return Err("the colour must be \"#RRGGBB\"".into()),
        };
        let Some(t) = crate::pipe_types::by_id(&f.pipe_type) else {
            return Err(format!("no pipe type has the code {}", f.pipe_type));
        };
        if !t
            .sizes
            .iter()
            .any(|z| (z.nominal_mm - f.nominal_mm).abs() < 1e-6)
        {
            return Err(format!(
                "the pipe type {} has no size {}",
                f.pipe_type, f.nominal_mm
            ));
        }
        check_number("height", f.height, -10.0, 100.0)?;
        check_number("slopePct", f.slope_pct, 0.0, 50.0)?;
        Ok(creabim_core::mep::SystemDef {
            code: keep(f.code),
            name: keep(f.name),
            kind: f.kind,
            color,
            pipe_type: keep(f.pipe_type),
            nominal_mm: f.nominal_mm,
            height: f.height,
            slope_pct: f.slope_pct,
            dashed: f.dashed,
            source: keep(f.source),
        })
    }

    fn to_file(&self) -> SystemFile {
        SystemFile {
            code: self.code.into(),
            name: self.name.into(),
            kind: self.kind,
            color: format!("#{:06x}", self.color),
            pipe_type: self.pipe_type.into(),
            nominal_mm: self.nominal_mm,
            height: self.height,
            slope_pct: self.slope_pct,
            dashed: self.dashed,
            source: self.source.into(),
        }
    }

    /// A system in place of a built-in one keeps its kind of calculation:
    /// a project's pipes in it are calculated by it.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.kind != old.kind {
            return Err("the kind of calculation differs from the built-in system".into());
        }
        Ok(())
    }

    fn same(&self, old: &Self) -> bool {
        creabim_core::mep::SystemDef {
            source: old.source,
            ..*self
        } == *old
    }
}

/// The systems: the built-in ones with the library's laid over them;
/// none when the library changes nothing. Given to the core as the
/// program starts (`creabim_core::mep::set_library`).
pub fn library_systems() -> Option<Vec<creabim_core::mep::SystemDef>> {
    use creabim_core::mep::{SystemDef, SYSTEMS as BUILT_IN};
    let dirs = dirs();
    if dirs.is_empty() {
        return None;
    }
    let (found, mut notes) = load_devices::<SystemDef>(SYSTEMS, dirs);
    let merged = if found.is_empty() {
        None
    } else {
        let (merged, more) = merge_devices(SYSTEMS, BUILT_IN, found);
        notes.extend(more);
        merged
    };
    record(notes);
    merged
}

/// The ranges of panel radiators: the built-in ones with the library's
/// laid over them; none when the library changes nothing. Given to the
/// catalogue as the program starts
/// (`creabim_core::catalogue::radiators::set_library`).
pub fn library_radiators() -> Option<Vec<creabim_core::catalogue::radiators::Range>> {
    use creabim_core::catalogue::radiators::{built_in_ranges, Range};
    let dirs = dirs();
    if dirs.is_empty() {
        return None;
    }
    let (found, mut notes) = load_devices::<Range>(RADIATORS, dirs);
    let merged = if found.is_empty() {
        None
    } else {
        let (merged, more) = merge_devices(RADIATORS, built_in_ranges(), found);
        notes.extend(more);
        merged
    };
    record(notes);
    merged
}

/// The device categories: each its folder, its name for people, how many
/// items are built in and how many with the library's (reading the
/// library when nothing asked for them yet).
pub fn device_counts() -> Vec<(&'static str, &'static str, usize, usize)> {
    use crate::{circpump, extractfans as xf};
    use creabim_core::catalogue::radiators as rad;
    vec![
        (
            SYSTEMS,
            "Systems (templates)",
            creabim_core::mep::SYSTEMS.len(),
            creabim_core::mep::systems().len(),
        ),
        (
            RADIATORS,
            "Ranges of panel radiators",
            rad::built_in_ranges().len(),
            rad::ranges().len(),
        ),
        (
            VALVES,
            "Valves with kv and presettings",
            crate::herzvalves::HERZ_VALVES.len(),
            crate::herzvalves::all().len(),
        ),
        (
            PUMPS,
            "Circulating pumps and pump groups",
            circpump::PUMPS.len(),
            circpump::all().len(),
        ),
        (FANS, "Extract fans", xf::FANS.len(), xf::fans().len()),
        (
            AIR_VALVES,
            "Extract valves",
            xf::VALVES.len(),
            xf::valves().len(),
        ),
        (
            AIR_OUTLETS,
            "Outlets to the outdoors",
            xf::OUTLETS.len(),
            xf::outlets().len(),
        ),
    ]
}

/// Write the built-in devices into `dir` as the library holds them, as a
/// pattern. Returns how many.
pub fn write_device_patterns(dir: &Path) -> std::io::Result<usize> {
    use crate::{circpump, extractfans as xf};
    Ok(
        write_device_pattern(SYSTEMS, dir, creabim_core::mep::SYSTEMS)?
            + write_device_pattern(
                RADIATORS,
                dir,
                creabim_core::catalogue::radiators::built_in_ranges(),
            )?
            + write_device_pattern(VALVES, dir, crate::herzvalves::HERZ_VALVES)?
            + write_device_pattern(PUMPS, dir, circpump::PUMPS)?
            + write_device_pattern(FANS, dir, xf::FANS)?
            + write_device_pattern(AIR_VALVES, dir, xf::VALVES)?
            + write_device_pattern(AIR_OUTLETS, dir, xf::OUTLETS)?,
    )
}

/// Pretty JSON with every list of plain numbers on one line (a curve's
/// point, a table's row), so that a table reads as a table.
pub fn numbers_on_a_line(pretty: &str) -> String {
    let mut out = String::with_capacity(pretty.len());
    let mut rest = pretty;
    while let Some(i) = rest.find('[') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let end = tail.find(']');
        let inner = end.map(|e| &tail[1..e]);
        match inner {
            Some(inner)
                if !inner.trim().is_empty()
                    && inner
                        .chars()
                        .all(|c| c.is_ascii_digit() || " \n\r\t,.-+eE".contains(c)) =>
            {
                let items: Vec<&str> = inner.split(',').map(str::trim).collect();
                out.push('[');
                out.push_str(&items.join(", "));
                out.push(']');
                rest = &tail[end.unwrap_or(0) + 1..];
            }
            _ => {
                out.push('[');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Text read from a file, kept for the rest of the run (an item of the
/// library lives as long as the program, as a built-in one does).
pub fn keep(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// A list read from a file, kept for the rest of the run.
pub fn keep_list<T>(v: Vec<T>) -> &'static [T] {
    Box::leak(v.into_boxed_slice())
}

/// A text of an item: not empty when `needed`, at most `max` characters.
pub fn check_text(what: &str, s: &str, needed: bool, max: usize) -> Result<(), String> {
    if needed && s.trim().is_empty() {
        return Err(format!("the item has no \"{what}\""));
    }
    if s.chars().count() > max {
        return Err(format!("\"{what}\" is longer than {max} characters"));
    }
    Ok(())
}

/// The source of an item's data: the maker's catalogue or data sheet.
pub fn check_source(s: &str) -> Result<(), String> {
    if s.trim().is_empty() {
        return Err(
            "no source of the data: give \"source\" (the maker's catalogue or data sheet)".into(),
        );
    }
    check_text("source", s, true, 1000)
}

/// A curve of points (flow, value): 2 to 500 of them, flow rising, every
/// value finite and within its range.
pub fn check_curve(what: &str, c: &[(f64, f64)], q_max: f64, v_max: f64) -> Result<(), String> {
    if c.len() < 2 || c.len() > 500 {
        return Err(format!("the curve \"{what}\" must have 2 to 500 points"));
    }
    for (i, &(q, v)) in c.iter().enumerate() {
        check_number(&format!("{what}[{i}] (flow)"), q, 0.0, q_max)?;
        check_number(&format!("{what}[{i}] (value)"), v, 0.0, v_max)?;
        if i > 0 && q <= c[i - 1].0 {
            return Err(format!("{what}[{i}]: the flow must rise"));
        }
    }
    Ok(())
}

/// A price: a real amount in euros (prices are kept only in €).
pub fn check_price(p: &Option<(f64, String)>) -> Result<(), String> {
    if let Some((v, cur)) = p {
        check_number("price", *v, 0.0, 1e7)?;
        if !cur.trim_start().starts_with('€') {
            return Err("a price must be in € (\"€\", \"€ bez DPH\", \"€ s DPH\")".into());
        }
        check_text("price", cur, true, 40)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("creabim-extlib-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[derive(serde::Deserialize, Debug, PartialEq)]
    struct Item {
        id: String,
        v: f64,
    }

    fn check(i: &Item) -> Result<(), String> {
        check_code(&i.id)?;
        check_number("v", i.v, 0.0, 10.0)
    }

    #[test]
    fn files_and_packs_are_read_later_winning_bad_ones_noted() {
        let d = temp("read");
        std::fs::create_dir_all(d.join("potrubia")).unwrap();
        std::fs::create_dir_all(d.join("vzor/potrubia")).unwrap();
        std::fs::write(d.join("potrubia/a.json"), r#"{"id":"A","v":1}"#).unwrap();
        std::fs::write(
            d.join("potrubia/b.json"),
            r#"[{"id":"B","v":2},{"id":"C","v":99}]"#,
        )
        .unwrap();
        std::fs::write(d.join("potrubia/c.json"), "{ broken").unwrap();
        std::fs::write(d.join("potrubia/notes.txt"), "not read").unwrap();
        std::fs::write(d.join("vzor/potrubia/a.json"), r#"{"id":"A","v":5}"#).unwrap();
        // a pack, with its folder at the top, one entry trying to leave it
        let f = std::fs::File::create(d.join("pack.zip")).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("kniznica/potrubia/a.json", o).unwrap();
        z.write_all(br#"{"id":"A","v":3}"#).unwrap();
        z.start_file("kniznica/potrubia/d.json", o).unwrap();
        z.write_all(br#"{"id":"D","v":4}"#).unwrap();
        z.start_file("../potrubia/e.json", o).unwrap();
        z.write_all(br#"{"id":"E","v":4}"#).unwrap();
        z.finish().unwrap();
        std::fs::write(d.join("broken.zip"), "no zip").unwrap();
        let (items, notes) = load::<Item>(PIPE_TYPES, std::slice::from_ref(&d), check, |i| &i.id);
        let got: Vec<(&str, f64)> = items.iter().map(|(i, _)| (i.id.as_str(), i.v)).collect();
        // the loose A after the pack's, the pattern never read, E never
        assert_eq!(got, [("A", 1.0), ("D", 4.0), ("B", 2.0)]);
        let rejected: Vec<&str> = notes
            .iter()
            .filter(|n| matches!(n.outcome, Outcome::Rejected(_)))
            .map(|n| n.from.rsplit(['/', '\\']).next().unwrap())
            .collect();
        assert_eq!(rejected, ["broken.zip", "b.json", "c.json"], "{notes:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_missing_folder_reads_nothing() {
        let (items, notes) = load::<Item>(
            PIPE_TYPES,
            &[PathBuf::from("/no/such/creabim/folder")],
            check,
            |i| &i.id,
        );
        assert!(items.is_empty() && notes.is_empty());
    }

    #[test]
    fn a_pack_that_lies_about_its_size_or_is_too_big_is_left_out() {
        let d = temp("big");
        let f = std::fs::File::create(d.join("big.zip")).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let o = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        z.start_file("potrubia/big.json", o).unwrap();
        // 9 MB of spaces packs into a few kB
        let chunk = vec![b' '; 1 << 20];
        for _ in 0..9 {
            z.write_all(&chunk).unwrap();
        }
        z.finish().unwrap();
        let (items, notes) = load::<Item>(PIPE_TYPES, std::slice::from_ref(&d), check, |i| &i.id);
        assert!(items.is_empty());
        assert_eq!(notes.len(), 1, "{notes:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The library's objects: the same object changes nothing, a new one
    /// is added under `kniznica/`, a changed one replaces the built-in one
    /// only keeping what it is; one with no source is refused.
    #[test]
    fn library_objects_add_and_replace_keeping_what_they_are() {
        use creabim_core::catalogue;
        let b = catalogue::built_in_starters();
        let basin = catalogue::starter("starter/washbasin").unwrap();
        let mut same = basin.clone();
        same.source = "test".into();
        let (m, notes) = merge_objects(b, vec![(same, "a".into())]);
        assert!(m.is_none());
        assert_eq!(notes[0].outcome, Outcome::Same);

        let mut new = basin.clone();
        new.key = "umyvadlo-x".into();
        new.source = "test".into();
        let mut wider = basin.clone();
        wider.source = "test".into();
        for p in &mut wider.object.parts {
            for v in &mut p.mesh.vertices {
                v.x *= 1.1;
            }
        }
        let mut other = basin.clone();
        other.source = "test".into();
        other.object.ifc = creabim_core::objects::IfcKind::new("IfcSanitaryTerminal", "SINK");
        let mut none = basin.clone();
        none.key = "starter/no-such".into();
        none.source = "test".into();
        let (m, notes) = merge_objects(
            b,
            vec![
                (new, "n".into()),
                (wider, "w".into()),
                (other, "o".into()),
                (none, "x".into()),
            ],
        );
        let m = m.unwrap();
        assert_eq!(m.len(), b.len() + 1);
        assert_eq!(m.last().unwrap().key, "kniznica/umyvadlo-x");
        let i = b.iter().position(|c| c.key == "starter/washbasin").unwrap();
        assert!(m[i].object.size().x > basin.object.size().x * 1.05);
        let outcomes: Vec<_> = notes.iter().map(|n| n.outcome.clone()).collect();
        assert_eq!(outcomes[0], Outcome::Added);
        assert_eq!(outcomes[1], Outcome::Replaced);
        assert!(matches!(outcomes[2], Outcome::Rejected(_)));
        assert!(matches!(outcomes[3], Outcome::Rejected(_)));
        // no source, a point far away
        let mut c = basin.clone();
        assert!(c.check_library().is_err());
        c.source = "test".into();
        assert!(c.check_library().is_ok());
        c.object.parts[0].mesh.vertices[0].x = 1e6;
        assert!(c.check_library().is_err());
    }

    /// The objects written as a pattern read back as the built-in ones.
    #[test]
    fn the_object_pattern_reads_back_the_same() {
        use creabim_core::objects::CatalogueObject;
        let d = temp("objects");
        let n = write_object_pattern(&d).unwrap();
        let (found, notes) = load(
            OBJECTS,
            std::slice::from_ref(&d),
            |c: &CatalogueObject| c.check_library(),
            |c: &CatalogueObject| &c.key,
        );
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(found.len(), n);
        let (merged, notes) = merge_objects(creabim_core::catalogue::built_in_starters(), found);
        let odd: Vec<_> = notes
            .iter()
            .filter(|n| n.outcome != Outcome::Same)
            .collect();
        assert!(odd.is_empty(), "{odd:?}");
        assert!(merged.is_none());
        assert!(
            notes.iter().all(|n| n.outcome == Outcome::Same),
            "{notes:?}"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Every built-in device written as a pattern reads back the same:
    /// nothing changes, every value whole (floats bit for bit).
    fn pattern_round_trip<T: Device>(category: &str, built_in: &'static [T]) {
        let d = temp(category);
        let n = write_device_pattern(category, &d, built_in).unwrap();
        assert_eq!(n, built_in.len());
        let (found, notes) = load_devices::<T>(category, std::slice::from_ref(&d));
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(found.len(), n);
        for (t, _) in &found {
            let b = built_in.iter().find(|b| b.code() == t.code()).unwrap();
            assert!(t == b, "{} differs after the pattern", t.code());
        }
        let (merged, notes) = merge_devices(category, built_in, found);
        assert!(merged.is_none());
        assert!(
            notes.iter().all(|n| n.outcome == Outcome::Same),
            "{notes:?}"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_device_patterns_read_back_the_same() {
        use crate::{circpump, extractfans as xf};
        pattern_round_trip(PUMPS, circpump::PUMPS);
        pattern_round_trip(SYSTEMS, creabim_core::mep::SYSTEMS);
        pattern_round_trip(VALVES, crate::herzvalves::HERZ_VALVES);
        pattern_round_trip(
            RADIATORS,
            creabim_core::catalogue::radiators::built_in_ranges(),
        );
        pattern_round_trip(FANS, xf::FANS);
        pattern_round_trip(AIR_VALVES, xf::VALVES);
        pattern_round_trip(AIR_OUTLETS, xf::OUTLETS);
    }

    #[test]
    fn library_devices_add_replace_and_reject() {
        use crate::circpump::CircPump;
        use crate::extractfans::{Accessory, Fan};
        let d = temp("devices");
        let dir = d.join(PUMPS);
        std::fs::create_dir_all(&dir).unwrap();
        // a new pump (made up for the test only), a corrected built-in one
        // and three that are not sound
        std::fs::write(
            dir.join("a.json"),
            r#"[
              {"id": "TEST-PUMP", "maker": "Test", "name": "T 1", "hMaxM": 2.0,
               "qMaxM3h": 1.0, "portMm": 130, "motorMm": [100, 90, 90],
               "duty": "heating", "source": "test data sheet"},
              {"id": "WILO-STARZ-NOVA-A", "maker": "Wilo", "name": "Star-Z NOVA A",
               "article": "4132761", "hMaxM": 1.0, "qMaxM3h": 0.4, "p1W": [3, 5],
               "connection": "G 1", "portMm": 138, "motorMm": [119, 83, 84],
               "weightKg": 1.05, "valves": true, "duty": "hotWater",
               "source": "corrected data sheet"},
              {"id": "NO-SOURCE", "maker": "X", "name": "Y", "hMaxM": 1, "qMaxM3h": 1,
               "portMm": 80, "motorMm": [1, 1, 1], "duty": "heating", "source": " "},
              {"id": "WILO-YONOS-PICO-15-1-6", "maker": "Wilo", "name": "Z", "hMaxM": 6,
               "qMaxM3h": 3.5, "portMm": 130, "motorMm": [1, 1, 1], "duty": "hotWater",
               "source": "s"},
              {"id": "BAD-NUMBER", "maker": "X", "name": "Y", "hMaxM": -1, "qMaxM3h": 1,
               "portMm": 80, "motorMm": [1, 1, 1], "duty": "heating", "source": "s"}
            ]"#,
        )
        .unwrap();
        let (found, notes) = load_devices::<CircPump>(PUMPS, std::slice::from_ref(&d));
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes.iter().any(|n| n.id == "NO-SOURCE"));
        assert!(notes.iter().any(|n| n.id == "BAD-NUMBER"));
        let (merged, notes) = merge_devices(PUMPS, crate::circpump::PUMPS, found);
        let merged = merged.unwrap();
        assert_eq!(merged.len(), crate::circpump::PUMPS.len() + 1);
        // built-in order kept, the new one last
        assert_eq!(merged.last().unwrap().id, "TEST-PUMP");
        assert_eq!(merged[0].weight_kg, 1.05);
        assert_eq!(merged[0].source, "corrected data sheet");
        let out = |id: &str| notes.iter().find(|n| n.id == id).unwrap().outcome.clone();
        assert_eq!(out("TEST-PUMP"), Outcome::Added);
        assert_eq!(out("WILO-STARZ-NOVA-A"), Outcome::Replaced);
        assert!(matches!(
            out("WILO-YONOS-PICO-15-1-6"),
            Outcome::Rejected(_)
        ));

        // a fan without a speed a project may name, a valve priced in Kč
        let fans = d.join(FANS);
        std::fs::create_dir_all(&fans).unwrap();
        let mut file = <Fan as Device>::to_file(&crate::extractfans::FANS[0]);
        file.speeds.truncate(1);
        std::fs::write(fans.join("f.json"), serde_json::to_string(&file).unwrap()).unwrap();
        let (found, notes) = load_devices::<Fan>(FANS, std::slice::from_ref(&d));
        assert!(notes.is_empty(), "{notes:?}");
        let (merged, notes) = merge_devices(FANS, crate::extractfans::FANS, found);
        assert!(merged.is_none());
        assert!(
            matches!(notes[0].outcome, Outcome::Rejected(_)),
            "{notes:?}"
        );
        let valves = d.join(AIR_VALVES);
        std::fs::create_dir_all(&valves).unwrap();
        let mut v = <Accessory as Device>::to_file(&crate::extractfans::VALVES[0]);
        v.id = "NEW-VALVE".into();
        v.price = Some((150.0, "Kč".into()));
        std::fs::write(valves.join("v.json"), serde_json::to_string(&v).unwrap()).unwrap();
        let (found, notes) = load_devices::<Accessory>(AIR_VALVES, std::slice::from_ref(&d));
        assert!(found.is_empty());
        assert!(matches!(notes[0].outcome, Outcome::Rejected(_)));
        // a bad curve: flow not rising
        v.price = None;
        v.loss = vec![(50.0, 10.0), (40.0, 20.0)];
        std::fs::write(valves.join("v.json"), serde_json::to_string(&v).unwrap()).unwrap();
        let (found, notes) = load_devices::<Accessory>(AIR_VALVES, std::slice::from_ref(&d));
        assert!(found.is_empty(), "{notes:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_valve_in_place_of_herzs_keeps_its_sizes_and_presettings() {
        use crate::herzvalves::{HerzValve, HERZ_VALVES};
        let ts = HERZ_VALVES.iter().find(|v| v.id == "HZ-TS90V").unwrap();
        let mut f = <HerzValve as Device>::to_file(ts);
        f.source = "corrected data sheet".into();
        let same = <HerzValve as Device>::from_file(f.clone()).unwrap();
        assert!(same.same(ts));
        assert!(same.keeps(ts).is_ok());
        let mut fewer = f.clone();
        fewer.presets.pop();
        let fewer = <HerzValve as Device>::from_file(fewer).unwrap();
        assert!(fewer.keeps(ts).is_err());
        let mut other = f.clone();
        other.kind = "nonsense".into();
        assert!(<HerzValve as Device>::from_file(other).is_err());
        let mut gas = f;
        gas.media = vec!["plyn".into()];
        assert!(<HerzValve as Device>::from_file(gas).is_err());
    }

    #[test]
    fn a_system_template_is_checked_and_keeps_its_kind() {
        use creabim_core::mep::{SystemDef, SystemKind, SYSTEMS as BUILT_IN};
        let sv = &BUILT_IN[0];
        let mut f = <SystemDef as Device>::to_file(sv);
        assert_eq!(f.color, "#2f6fde");
        f.code = "TV2".into();
        f.name = "Teplá voda – 2. okruh".into();
        f.kind = SystemKind::HotWater;
        f.source = "test".into();
        let tv2 = <SystemDef as Device>::from_file(f.clone()).unwrap();
        let (merged, notes) = merge_devices(SYSTEMS, BUILT_IN, vec![(tv2, "a".into())]);
        assert_eq!(notes[0].outcome, Outcome::Added);
        let merged = merged.unwrap();
        assert_eq!(merged.len(), BUILT_IN.len() + 1);
        assert_eq!(merged.last().unwrap().code, "TV2");
        // SV may not become hot water
        let mut sv2 = f.clone();
        sv2.code = "SV".into();
        let sv2 = <SystemDef as Device>::from_file(sv2).unwrap();
        assert!(sv2.keeps(sv).is_err());
        let mut bad = f.clone();
        bad.color = "blue".into();
        assert!(<SystemDef as Device>::from_file(bad).is_err());
        let mut bad = f.clone();
        bad.nominal_mm = 21.0;
        assert!(<SystemDef as Device>::from_file(bad).is_err());
        let mut bad = f;
        bad.pipe_type = "NOPE".into();
        assert!(<SystemDef as Device>::from_file(bad).is_err());
    }

    #[test]
    fn codes_and_numbers_are_checked() {
        assert!(check_code("HERZ").is_ok());
        assert!(check_code("WPP-RCT_2").is_ok());
        assert!(check_code("").is_err());
        assert!(check_code("../x").is_err());
        assert!(check_code("a b").is_err());
        assert!(check_number("d", f64::NAN, 0.0, 1.0).is_err());
        assert!(check_number("d", -1.0, 0.0, 1.0).is_err());
    }
}
