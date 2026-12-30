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

/// The category of the drains' accessories (vent heads, air admittance
/// valves, condensate traps and funnels): `crate::drainacc::DrainProduct`.
pub const DRAIN_PARTS: &str = "kanalizacia-prislusenstvo";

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

/// The ranges of towel radiators:
/// `creabim_core::catalogue::towels::TowelRange`.
pub const TOWELS: &str = "rebrikove-radiatory";

/// The ranges of underfloor heating manifolds:
/// `creabim_core::catalogue::ufhmanifold::ManifoldRange`.
pub const MANIFOLDS: &str = "rozdelovace-ufh";

/// The materials of the base a new project takes
/// (`creabim_core::skbase::BaseMaterial`).
pub const MATERIALS: &str = "materialy";

/// The build-ups of walls, floors, roofs and ceilings of the base
/// (`creabim_core::skbase::BuildUp`), their layers by material id.
pub const BUILD_UPS: &str = "skladby";

/// The pipe insulations (`crate::pipeinsul::Insulation`).
pub const INSULATION: &str = "izolacie-potrubi";

/// The central heat recovery units (`crate::recuperation::Unit`).
pub const HR_UNITS: &str = "rekuperacne-jednotky";

/// The room heat recovery units in the outer wall
/// (`crate::recuperation::RoomUnit`).
pub const HR_ROOM_UNITS: &str = "rekuperacia-izbove";

/// The parts of heat recovery ventilation (ducts, boxes, valves, the
/// controller): `crate::recuperation::Item`, each by its key.
pub const HR_PARTS: &str = "rekuperacia-polozky";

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
    wait_prepared();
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
    /// The code of the built-in item whose file this is, as the program
    /// wrote it and unchanged since: the same as the built-in item, so not
    /// read again (the text is empty).
    pub same: Option<String>,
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
    let own = own_files(dir);
    for f in files {
        let from = f.display().to_string();
        if let Some(code) = own.as_ref().and_then(|own| unchanged(own, category, &f)) {
            entries.push(Entry {
                from,
                text: String::new(),
                same: Some(code),
            });
            continue;
        }
        match read_file(&f) {
            Ok(text) => entries.push(Entry {
                from,
                text,
                same: None,
            }),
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
        found.push((
            parts.join("/"),
            Entry {
                from,
                text,
                same: None,
            },
        ));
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
            if let Some(code) = &e.same {
                items.retain(|(x, _)| id(x) != code);
                notes.push(same_note(category, code, &e.from));
                continue;
            }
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
    write_files(dir, &object_pattern_files()?)
}

/// The built-in objects as the library holds them: each its file
/// (`objekty/<name>.json`) and its text.
pub fn object_pattern_files() -> std::io::Result<Vec<(String, String)>> {
    creabim_core::catalogue::built_in_starters()
        .iter()
        .map(|c| {
            let name = c.key.rsplit('/').next().unwrap_or("object");
            let mut c = c.clone();
            if c.source.is_empty() {
                c.source = "CreaBIM (vstavaný objekt)".into();
            }
            let text = serde_json::to_string(&c).map_err(std::io::Error::other)?;
            Ok((format!("{OBJECTS}/{name}.json"), text))
        })
        .collect()
}

/// What became of an object added to the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Added {
    /// Written as a new file.
    New(PathBuf),
    /// The file was there with the same object: nothing written.
    Same(PathBuf),
    /// The file was there with another object of the code: written over,
    /// the earlier one kept beside it as `<code>.json.predtym` (not read).
    Replaced(PathBuf),
}

/// Add catalogue object `c` (read from a maker's IFC file, say) to the
/// library folder `dir` as `objekty/<code>.json`, `<code>` its key after
/// `kniznica/`: checked as the library checks it as it starts, written
/// whole (never half a file), no larger than the library reads. A file
/// of the program's own built-in objects is never written over.
pub fn add_object(dir: &Path, c: &creabim_core::objects::CatalogueObject) -> Result<Added, String> {
    c.check_library()?;
    let code = c.key.strip_prefix(OBJECT_PREFIX).ok_or_else(|| {
        format!("the key of an object added to the library starts {OBJECT_PREFIX}")
    })?;
    check_code_len(code, 80)?;
    if code.is_empty()
        || !code
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
    {
        return Err(format!(
            "the code {code} is not lower-case letters, digits and hyphens"
        ));
    }
    let rel = format!("{OBJECTS}/{code}.json");
    if creabim_core::catalogue::built_in_starters()
        .iter()
        .any(|b| b.key.rsplit('/').next() == Some(code))
    {
        return Err(format!("{rel} is the file of a built-in object"));
    }
    let text = serde_json::to_string(c).map_err(|e| e.to_string())?;
    if text.len() as u64 > MAX_FILE {
        return Err(format!(
            "the object is too detailed: its file would be larger than {} MB",
            MAX_FILE >> 20
        ));
    }
    let path = in_dir(dir, &rel);
    let before = std::fs::read(&path).ok();
    match before {
        Some(b) if b == text.as_bytes() => Ok(Added::Same(path)),
        Some(b) => {
            let mut keep = path.as_os_str().to_owned();
            keep.push(".predtym");
            write_whole(Path::new(&keep), &b).map_err(|e| e.to_string())?;
            write_whole(&path, text.as_bytes()).map_err(|e| e.to_string())?;
            Ok(Added::Replaced(path))
        }
        None => {
            write_whole(&path, text.as_bytes()).map_err(|e| e.to_string())?;
            Ok(Added::New(path))
        }
    }
}

/// Write `files` (each its path in the library, with `/`, and its text)
/// into `dir`. Returns how many.
pub fn write_files(dir: &Path, files: &[(String, String)]) -> std::io::Result<usize> {
    for (rel, text) in files {
        let path = in_dir(dir, rel);
        if let Some(up) = path.parent() {
            std::fs::create_dir_all(up)?;
        }
        std::fs::write(path, text)?;
    }
    Ok(files.len())
}

/// The path of `rel` (a path in the library, with `/`) in `dir`.
fn in_dir(dir: &Path, rel: &str) -> PathBuf {
    rel.split('/')
        .fold(dir.to_path_buf(), |p, part| p.join(part))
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
            if let Some(code) = &e.same {
                items.retain(|(x, _)| x.code() != code);
                notes.push(same_note(category, code, &e.from));
                continue;
            }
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
    write_files(dir, &device_pattern_files(category, built_in)?)
}

/// The built-in items of `T` as the library holds them: each its file
/// (`<category>/<code>.json`) and its text.
pub fn device_pattern_files<T: Device>(
    category: &str,
    built_in: &[T],
) -> std::io::Result<Vec<(String, String)>> {
    built_in
        .iter()
        .map(|t| {
            let mut v = serde_json::to_value(t.to_file()).map_err(std::io::Error::other)?;
            strip_unset(&mut v);
            let text = serde_json::to_string_pretty(&v).map_err(std::io::Error::other)?;
            Ok((
                format!("{category}/{}.json", t.code()),
                numbers_on_a_line(&text),
            ))
        })
        .collect()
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

impl Device for creabim_core::catalogue::towels::TowelRange {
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
        creabim_core::catalogue::towels::TowelRange::keeps(self, old)
    }

    fn same(&self, old: &Self) -> bool {
        let mut a = self.clone();
        a.source = old.source.clone();
        a == *old
    }
}

impl Device for creabim_core::catalogue::ufhmanifold::ManifoldRange {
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
        creabim_core::catalogue::ufhmanifold::ManifoldRange::keeps(self, old)
    }

    fn same(&self, old: &Self) -> bool {
        let mut a = self.clone();
        a.source = old.source.clone();
        a == *old
    }
}

/// The ranges of underfloor heating manifolds: the built-in ones with
/// the library's laid over them; none when it changes nothing.
pub fn library_manifolds() -> Option<Vec<creabim_core::catalogue::ufhmanifold::ManifoldRange>> {
    use creabim_core::catalogue::ufhmanifold::{built_in_ranges, ManifoldRange};
    let dirs = dirs();
    if dirs.is_empty() {
        return None;
    }
    let (found, mut notes) = load_devices::<ManifoldRange>(MANIFOLDS, dirs);
    let merged = if found.is_empty() {
        None
    } else {
        let (merged, more) = merge_devices(MANIFOLDS, built_in_ranges(), found);
        notes.extend(more);
        merged
    };
    record(notes);
    merged
}

/// The ranges of towel radiators: the built-in ones with the library's
/// laid over them; none when it changes nothing. Given to the catalogue
/// as the program starts (`towels::set_library`).
pub fn library_towels() -> Option<Vec<creabim_core::catalogue::towels::TowelRange>> {
    use creabim_core::catalogue::towels::{built_in_ranges, TowelRange};
    let dirs = dirs();
    if dirs.is_empty() {
        return None;
    }
    let (found, mut notes) = load_devices::<TowelRange>(TOWELS, dirs);
    let merged = if found.is_empty() {
        None
    } else {
        let (merged, more) = merge_devices(TOWELS, built_in_ranges(), found);
        notes.extend(more);
        merged
    };
    record(notes);
    merged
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
impl Device for creabim_core::skbase::BaseMaterial {
    type File = Self;

    fn code(&self) -> &str {
        &self.id
    }

    /// Whole and sound: a code, a name, a group, a real λ, density and
    /// sound insulation where given, a colour, the source of its values.
    fn from_file(f: Self) -> Result<Self, String> {
        check_code_len(&f.id, 60)?;
        if f.name.trim().is_empty() {
            return Err("the item has no name".into());
        }
        if f.category.trim().is_empty() {
            return Err("the material has no group (\"category\")".into());
        }
        check_number("λ", f.lambda, 1e-4, 1000.0)?;
        if let Some(d) = f.density {
            check_number("density", d, 0.1, 30_000.0)?;
        }
        if let Some(rw) = f.rw {
            check_number("Rw", rw, 0.0, 120.0)?;
        }
        let hex = f.color.strip_prefix('#').unwrap_or("");
        if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("the colour {} is not #RRGGBB", f.color));
        }
        if f.source.trim().is_empty() {
            return Err(
                "no source of the data: give \"source\" (the maker's catalogue or data sheet)"
                    .into(),
            );
        }
        Ok(f)
    }

    fn to_file(&self) -> Self {
        self.clone()
    }

    /// Projects know a material by its name: one in place of a built-in
    /// keeps it, so a project's own copy stays the one it has.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.name != old.name {
            return Err(format!(
                "the name differs from the built-in material's ({}): projects know a material by its name",
                old.name
            ));
        }
        Ok(())
    }

    fn same(&self, old: &Self) -> bool {
        let mut a = self.clone();
        a.source = old.source.clone();
        a == *old
    }
}

impl Device for creabim_core::skbase::BuildUp {
    type File = Self;

    fn code(&self) -> &str {
        &self.id
    }

    /// Whole and sound: a code, a name, 1 to 30 layers each of a material
    /// and a real thickness, the source.
    fn from_file(f: Self) -> Result<Self, String> {
        check_code_len(&f.id, 80)?;
        if f.name.trim().is_empty() {
            return Err("the item has no name".into());
        }
        if f.layers.is_empty() || f.layers.len() > 30 {
            return Err("a build-up has 1 to 30 layers".into());
        }
        for l in &f.layers {
            if l.material.trim().is_empty() {
                return Err("a layer has no material".into());
            }
            check_number("thickness", l.mm, 0.01, 5000.0)?;
        }
        if let Some(rw) = f.rw {
            check_number("Rw", rw, 0.0, 120.0)?;
        }
        if let Some(d) = &f.fire_doc {
            if d.fire.trim().is_empty() || d.source.trim().is_empty() {
                return Err(
                    "a fire resistance needs its value and the maker's document giving it".into(),
                );
            }
        }
        if f.source.trim().is_empty() {
            return Err(
                "no source of the data: give \"source\" (the maker's catalogue or data sheet)"
                    .into(),
            );
        }
        Ok(f)
    }

    fn to_file(&self) -> Self {
        self.clone()
    }

    /// Projects know a build-up by its name: one in place of a built-in
    /// keeps it and what it is for.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.name != old.name || self.usage != old.usage {
            return Err(format!(
                "the name or use differs from the built-in build-up's ({}): projects know a build-up by its name",
                old.name
            ));
        }
        Ok(())
    }

    fn same(&self, old: &Self) -> bool {
        let mut a = self.clone();
        a.source = old.source.clone();
        a == *old
    }
}

/// The materials and build-ups of the base: the built-in ones with the
/// library's laid over them, none when the library changes nothing. A
/// new item whose name another has already is left out (projects know
/// them by name), as is a build-up with a layer of no known material.
pub fn library_base() -> Option<BaseLists> {
    let dirs = dirs();
    if dirs.is_empty() {
        return None;
    }
    let (lists, notes) = base_in(dirs);
    record(notes);
    lists
}

type BaseLists = (
    Vec<creabim_core::skbase::BaseMaterial>,
    Vec<creabim_core::skbase::BuildUp>,
);

/// [`library_base`] of `dirs`, with its notes.
pub fn base_in(dirs: &[PathBuf]) -> (Option<BaseLists>, Vec<Note>) {
    use creabim_core::skbase::{self, BaseMaterial, BuildUp};
    let (found, mut notes) = load_devices::<BaseMaterial>(MATERIALS, dirs);
    let found = unique_names(
        MATERIALS,
        skbase::built_in_materials(),
        found,
        &mut notes,
        |m| (&m.id, &m.name),
    );
    let (materials, more) = merge_devices(MATERIALS, skbase::built_in_materials(), found);
    notes.extend(more);
    let (found, more) = load_devices::<BuildUp>(BUILD_UPS, dirs);
    notes.extend(more);
    let found = unique_names(
        BUILD_UPS,
        skbase::built_in_build_ups(),
        found,
        &mut notes,
        |t| (&t.id, &t.name),
    );
    let known = materials.as_deref().unwrap_or(skbase::built_in_materials());
    let found: Vec<(BuildUp, String)> = found
        .into_iter()
        .filter(|(t, from)| {
            match t
                .layers
                .iter()
                .find(|l| !known.iter().any(|m| m.id == l.material))
            {
                None => true,
                Some(l) => {
                    notes.push(Note {
                        category: BUILD_UPS.to_string(),
                        id: t.id.clone(),
                        from: from.clone(),
                        outcome: Outcome::Rejected(format!(
                            "no material has the code {}",
                            l.material
                        )),
                    });
                    false
                }
            }
        })
        .collect();
    let (ups, more) = merge_devices(BUILD_UPS, skbase::built_in_build_ups(), found);
    notes.extend(more);
    if materials.is_none() && ups.is_none() {
        return (None, notes);
    }
    (
        Some((
            materials.unwrap_or_else(|| skbase::built_in_materials().to_vec()),
            ups.unwrap_or_else(|| skbase::built_in_build_ups().to_vec()),
        )),
        notes,
    )
}

/// `found` without the new items (codes not built in) whose name a
/// built-in item or an earlier new one has, each with a note.
fn unique_names<T: Device>(
    category: &str,
    built_in: &[T],
    found: Vec<(T, String)>,
    notes: &mut Vec<Note>,
    key: impl Fn(&T) -> (&String, &String),
) -> Vec<(T, String)> {
    let mut names: Vec<String> = built_in.iter().map(|b| key(b).1.clone()).collect();
    let mut out = vec![];
    for (t, from) in found {
        let (code, name) = key(&t);
        let new = !built_in.iter().any(|b| key(b).0 == code);
        if new && names.contains(name) {
            notes.push(Note {
                category: category.to_string(),
                id: code.clone(),
                from,
                outcome: Outcome::Rejected(format!(
                    "another item is named {name}: projects know it by its name"
                )),
            });
            continue;
        }
        names.push(name.clone());
        out.push((t, from));
    }
    out
}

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
    let hr_built = crate::recuperation::built_in_catalogue();
    let hr = crate::recuperation::catalogue();
    let mut out = vec![
        (
            MATERIALS,
            "Materials",
            creabim_core::skbase::built_in_materials().len(),
            creabim_core::skbase::materials().len(),
        ),
        (
            BUILD_UPS,
            "Build-ups of walls, floors, roofs and ceilings",
            creabim_core::skbase::built_in_build_ups().len(),
            creabim_core::skbase::build_ups().len(),
        ),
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
            TOWELS,
            "Ranges of towel radiators",
            creabim_core::catalogue::towels::built_in_ranges().len(),
            creabim_core::catalogue::towels::ranges().len(),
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
        (
            DRAIN_PARTS,
            "Drain accessories (vent heads, air admittance valves, condensate traps)",
            crate::drainacc::PRODUCTS.len(),
            crate::drainacc::all().len(),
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
        (
            MANIFOLDS,
            "Ranges of underfloor heating manifolds",
            creabim_core::catalogue::ufhmanifold::built_in_ranges().len(),
            creabim_core::catalogue::ufhmanifold::ranges().len(),
        ),
        (
            INSULATION,
            "Pipe insulations",
            crate::pipeinsul::built_in().len(),
            crate::pipeinsul::products().len(),
        ),
        (
            HR_UNITS,
            "Central heat recovery units",
            hr_built.units.len(),
            hr.units.len(),
        ),
        (
            HR_ROOM_UNITS,
            "Room heat recovery units",
            hr_built.room_units.len(),
            hr.room_units.len(),
        ),
        (
            HR_PARTS,
            "Parts of heat recovery ventilation",
            hr_built.items.len(),
            hr.items.len(),
        ),
    ];
    // The building's tables right after its materials and build-ups.
    let tables = crate::libtables::counts();
    out.splice(2..2, tables);
    out
}

/// Write the built-in devices into `dir` as the library holds them, as a
/// pattern. Returns how many.
pub fn write_device_patterns(dir: &Path) -> std::io::Result<usize> {
    write_files(dir, &all_device_pattern_files()?)
}

/// The built-in devices as the library holds them: each its file and its
/// text.
pub fn all_device_pattern_files() -> std::io::Result<Vec<(String, String)>> {
    use crate::{circpump, extractfans as xf};
    let mut out = device_pattern_files(SYSTEMS, creabim_core::mep::SYSTEMS)?;
    out.extend(device_pattern_files(
        RADIATORS,
        creabim_core::catalogue::radiators::built_in_ranges(),
    )?);
    out.extend(device_pattern_files(
        VALVES,
        crate::herzvalves::HERZ_VALVES,
    )?);
    out.extend(device_pattern_files(PUMPS, circpump::PUMPS)?);
    out.extend(device_pattern_files(
        DRAIN_PARTS,
        crate::drainacc::PRODUCTS,
    )?);
    out.extend(device_pattern_files(FANS, xf::FANS)?);
    out.extend(device_pattern_files(AIR_VALVES, xf::VALVES)?);
    out.extend(device_pattern_files(AIR_OUTLETS, xf::OUTLETS)?);
    out.extend(device_pattern_files(
        TOWELS,
        creabim_core::catalogue::towels::built_in_ranges(),
    )?);
    out.extend(device_pattern_files(
        INSULATION,
        crate::pipeinsul::built_in(),
    )?);
    out.extend(device_pattern_files(
        MANIFOLDS,
        creabim_core::catalogue::ufhmanifold::built_in_ranges(),
    )?);
    let hr = crate::recuperation::built_in_catalogue();
    out.extend(device_pattern_files(HR_UNITS, &hr.units)?);
    out.extend(device_pattern_files(HR_ROOM_UNITS, &hr.room_units)?);
    out.extend(device_pattern_files(HR_PARTS, &hr.items)?);
    out.extend(device_pattern_files(
        MATERIALS,
        creabim_core::skbase::built_in_materials(),
    )?);
    out.extend(device_pattern_files(
        BUILD_UPS,
        creabim_core::skbase::built_in_build_ups(),
    )?);
    out.extend(crate::libtables::pattern_files()?);
    Ok(out)
}

/// Every built-in item as the library holds it (pipe types, objects,
/// devices): each its file and its text.
pub fn built_in_files() -> std::io::Result<Vec<(String, String)>> {
    let mut out = crate::pipe_types::pattern_files()?;
    out.extend(object_pattern_files()?);
    out.extend(all_device_pattern_files()?);
    Ok(out)
}

/// The program's own library folder and its files as this build wrote
/// them: each (path in the library) with its check sum and the code of
/// its item. Set by [`write_built_in`] once the folder is up to date.
static OWN: Mutex<Option<(PathBuf, OwnFiles)>> = Mutex::new(None);

/// The program's own files: each (path in the library) with its check
/// sum and its item's code.
type OwnFiles = std::collections::HashMap<String, (String, String)>;

/// The program's own files in `dir`, if it is its own library folder.
fn own_files(dir: &Path) -> Option<OwnFiles> {
    let own = OWN.lock().ok()?;
    let (d, files) = own.as_ref()?;
    (d == dir).then(|| files.clone())
}

/// The code of the built-in item whose file `f` is, where it is just as
/// this build wrote it.
fn unchanged(own: &OwnFiles, category: &str, f: &Path) -> Option<String> {
    let name = f.file_name()?.to_str()?;
    let (sum, code) = own.get(&format!("{category}/{name}"))?;
    if std::fs::metadata(f).ok()?.len() > MAX_FILE {
        return None;
    }
    let bytes = std::fs::read(f).ok()?;
    (check_sum(&bytes) == *sum).then(|| code.clone())
}

/// The note of a file the same as the built-in item.
fn same_note(category: &str, code: &str, from: &str) -> Note {
    Note {
        category: category.to_string(),
        id: code.to_string(),
        from: from.to_string(),
        outcome: Outcome::Same,
    }
}

/// The code of the built-in item written as `rel` (`<category>/<code>.json`;
/// an object's file is named by the end of its key).
fn code_of(rel: &str) -> String {
    let (category, name) = rel.split_once('/').unwrap_or(("", rel));
    let stem = name.strip_suffix(".json").unwrap_or(name);
    if category == OBJECTS {
        if let Some(c) = creabim_core::catalogue::built_in_starters()
            .iter()
            .find(|c| c.key.rsplit('/').next() == Some(stem))
        {
            return c.key.clone();
        }
    }
    stem.to_string()
}

/// The file in the library's own folder recording what the program
/// wrote into it: each file with the check sum of the text written.
pub const WRITTEN: &str = "vstavane-prvky.tsv";

/// What [`write_built_in`] did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
    /// Built-in items in the folder now, as the program has them.
    pub items: usize,
    /// Files written (new, or the program's own of an earlier version).
    pub written: usize,
    /// Files changed by hand (or of the same name, put there by hand):
    /// left as they are, so they win over the built-in item where they
    /// are sound.
    pub kept: usize,
    /// The program's own files of items no longer built in, removed.
    pub removed: usize,
    /// Files that could not be read or written.
    pub failed: usize,
}

/// Write every built-in item into the library folder `dir` (George
/// 2026-12-06: everything the program has is read from the library), so
/// that each can be seen, copied and changed there and is read from
/// there as the program starts. A file is written where none is, or
/// where it is still the program's own of an earlier version (its check
/// sum as recorded in [`WRITTEN`]): a correction of the program reaches
/// it. A file changed by hand is never overwritten; it stays, and wins
/// over the built-in item where it keeps what projects rely on. Each
/// file is written whole (a temporary file renamed), so nothing reads
/// half a file.
///
/// `stamp` names the program's build: where the record holds the same
/// and every file it lists is there, nothing is compared (the next
/// starts of the same program take a look at the files only).
pub fn write_built_in(dir: &Path, stamp: &str) -> std::io::Result<Written> {
    let done = match up_to_date(dir, stamp) {
        Some(own) => Written {
            items: own.len(),
            ..Written::default()
        },
        None => write_built_in_files(dir, &built_in_files()?, stamp)?,
    };
    // the files as written: not read again where unchanged
    if let Some(own) = up_to_date(dir, stamp) {
        if let Ok(mut o) = OWN.lock() {
            *o = Some((dir.to_path_buf(), own));
        }
    }
    Ok(done)
}

/// The program's own files the record lists (each with its check sum
/// and its item's code; a file changed by hand without), where the build
/// `stamp` wrote it and every file it lists is there.
fn up_to_date(dir: &Path, stamp: &str) -> Option<OwnFiles> {
    if stamp.is_empty() {
        return None;
    }
    let text = std::fs::read_to_string(dir.join(WRITTEN)).ok()?;
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    let first = lines.next()?;
    if first.strip_prefix(STAMP)?.trim() != stamp {
        return None;
    }
    let mut own = std::collections::HashMap::new();
    for l in lines {
        let mut f = l.split('\t');
        let rel = f.next()?;
        let sum = f.next()?;
        if !own_file(rel) || !in_dir(dir, rel).is_file() {
            return None;
        }
        if let Some(code) = f.next().filter(|c| !c.is_empty()) {
            own.insert(rel.to_string(), (sum.to_string(), code.to_string()));
        }
    }
    Some(own)
}

/// The record's line naming the build that wrote it.
const STAMP: &str = "@program\t";

/// [`write_built_in`] with the built-in files given.
pub fn write_built_in_files(
    dir: &Path,
    files: &[(String, String)],
    stamp: &str,
) -> std::io::Result<Written> {
    let record_path = dir.join(WRITTEN);
    let before: std::collections::HashMap<String, String> = std::fs::read_to_string(&record_path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with(STAMP))
        .filter_map(|l| l.split_once('\t'))
        .map(|(f, h)| {
            let sum = h.split('\t').next().unwrap_or_default();
            (f.to_string(), sum.trim().to_string())
        })
        .collect();
    let mut after: Vec<(String, String, bool)> = vec![];
    let mut done = Written {
        items: files.len(),
        ..Written::default()
    };
    for (rel, text) in files {
        let sum = check_sum(text.as_bytes());
        let path = in_dir(dir, rel);
        let was = before.get(rel);
        if was == Some(&sum) && path.is_file() {
            // as written before: whatever it holds now stays
            after.push((rel.clone(), sum, true));
            continue;
        }
        let write = match std::fs::read(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
            Err(_) => {
                done.failed += 1;
                false
            }
            Ok(now) if now == text.as_bytes() => {
                after.push((rel.clone(), sum.clone(), true));
                false
            }
            // the program's own file of an earlier version
            Ok(now) if was == Some(&check_sum(&now)) => true,
            Ok(_) => {
                done.kept += 1;
                if let Some(was) = was {
                    after.push((rel.clone(), was.clone(), false));
                }
                false
            }
        };
        if write {
            match write_whole(&path, text.as_bytes()) {
                Ok(()) => {
                    done.written += 1;
                    after.push((rel.clone(), sum, true));
                }
                Err(_) => done.failed += 1,
            }
        }
    }
    // the program's own files of items it no longer has
    for (rel, sum) in &before {
        if files.iter().any(|(f, _)| f == rel) || !own_file(rel) {
            continue;
        }
        let path = in_dir(dir, rel);
        match std::fs::read(&path) {
            Ok(now) if check_sum(&now) == *sum => match std::fs::remove_file(&path) {
                Ok(()) => done.removed += 1,
                Err(_) => {
                    done.failed += 1;
                    after.push((rel.clone(), sum.clone(), false));
                }
            },
            Ok(_) => {}
            Err(_) => {}
        }
    }
    after.sort();
    let mut text = String::from(
        "# CreaBIM: vstavané prvky, ktoré program zapísal do knižnice (súbor, kontrolný súčet).\n\
         # Súbor zmenený rukou program neprepíše. Tento zoznam nemeňte.\n",
    );
    // a build that could not write every file looks again next time
    if done.failed == 0 {
        text.push_str(&format!("{STAMP}{stamp}\n"));
    }
    for (rel, sum, current) in &after {
        if *current {
            text.push_str(&format!("{rel}\t{sum}\t{}\n", code_of(rel)));
        } else {
            text.push_str(&format!("{rel}\t{sum}\n"));
        }
    }
    let old_text = std::fs::read_to_string(&record_path).unwrap_or_default();
    if old_text != text {
        write_whole(&record_path, text.as_bytes())?;
    }
    Ok(done)
}

/// Whether `rel` may name one of the program's own files: a `.json` file
/// right in the folder of a category, nothing else (the record is a file
/// anyone could change).
fn own_file(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    parts.len() == 2
        && CATEGORIES.contains(&parts[0])
        && parts[1].ends_with(".json")
        && !parts[1].starts_with('.')
        && !parts[1].contains(['\\', ':'])
}

/// Every category's folder.
pub const CATEGORIES: [&str; 24] = [
    PIPE_TYPES,
    OBJECTS,
    PUMPS,
    DRAIN_PARTS,
    FANS,
    AIR_VALVES,
    AIR_OUTLETS,
    RADIATORS,
    VALVES,
    SYSTEMS,
    HR_UNITS,
    HR_ROOM_UNITS,
    HR_PARTS,
    TOWELS,
    INSULATION,
    MANIFOLDS,
    MATERIALS,
    BUILD_UPS,
    crate::libtables::CHIMNEYS,
    crate::libtables::LINTELS,
    crate::libtables::VELOX,
    crate::libtables::KARI,
    crate::libtables::STEEL,
    crate::libtables::DRYWALL,
];

/// The check sum of a file as [`WRITTEN`] records it (FNV-1a, 64 bits).
fn check_sum(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Write `bytes` to `path` whole: into a temporary file beside it, then
/// renamed over it.
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(up) = path.parent() {
        std::fs::create_dir_all(up)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".zapisuje-sa");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

static PREPARING: Mutex<bool> = Mutex::new(false);
/// The thread preparing the folder: it never waits on itself.
static PREPARER: Mutex<Option<std::thread::ThreadId>> = Mutex::new(None);
static PREPARED: std::sync::Condvar = std::sync::Condvar::new();

/// While the program writes its built-in items into the library folder
/// (on a thread of its own as it starts), reading the library waits;
/// dropping the guard lets it go on, also when the writing failed.
pub struct Preparing(());

impl Preparing {
    /// Reading the library waits from now till the guard is dropped.
    pub fn start() -> Preparing {
        if let Ok(mut p) = PREPARING.lock() {
            *p = true;
        }
        Preparing(())
    }
}

impl Drop for Preparing {
    fn drop(&mut self) {
        if let Ok(mut p) = PREPARING.lock() {
            *p = false;
        }
        PREPARED.notify_all();
    }
}

/// Mark the current thread as the one preparing the library folder.
pub fn preparing_here() {
    if let Ok(mut t) = PREPARER.lock() {
        *t = Some(std::thread::current().id());
    }
}

/// How many times the thread preparing the folder asked for the library
/// meanwhile: it must not (what it writes is the built-in items only, and
/// an item read then could come from a file half way through being
/// brought up to date). The tests hold it at 0; the program logs it.
static TOUCHED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// See [`TOUCHED`].
pub fn touched_while_preparing() -> usize {
    TOUCHED.load(std::sync::atomic::Ordering::Relaxed)
}

/// The longest reading the library waits for its folder to be prepared:
/// past it, it goes on (a folder on a slow network disk must not hold the
/// program up).
const PREPARE_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

/// Wait while the library folder is being prepared by another thread,
/// [`PREPARE_WAIT`] at most; the preparing thread itself never waits.
fn wait_prepared() {
    let me = std::thread::current().id();
    let Ok(mut p) = PREPARING.lock() else {
        return;
    };
    if !*p {
        return;
    }
    if PREPARER.lock().is_ok_and(|t| *t == Some(me)) {
        TOUCHED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return;
    }
    let until = std::time::Instant::now() + PREPARE_WAIT;
    while *p {
        let left = until.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return;
        }
        match PREPARED.wait_timeout(p, left) {
            Ok((next, _)) => p = next,
            Err(_) => return,
        }
    }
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

    /// Held by a test that writes the program's own library: the program
    /// has one ([`OWN`]), so two such tests at once would mix theirs up.
    fn own_library() -> std::sync::MutexGuard<'static, ()> {
        static ONE: Mutex<()> = Mutex::new(());
        ONE.lock().unwrap_or_else(|e| e.into_inner())
    }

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

    /// The base's materials and build-ups, written as the library holds
    /// them, read back the same; a file changed by hand replaces or adds,
    /// one that would break what projects know (a name, a use, a material
    /// that is not there) is left out with the reason.
    #[test]
    fn materials_and_build_ups_read_back_and_change_by_hand() {
        use creabim_core::skbase::{self, BaseMaterial, BuildUp};
        pattern_round_trip::<BaseMaterial>(MATERIALS, skbase::built_in_materials());
        pattern_round_trip::<BuildUp>(BUILD_UPS, skbase::built_in_build_ups());
        let d = temp("base");
        write_files(
            &d,
            &device_pattern_files(MATERIALS, skbase::built_in_materials()).unwrap(),
        )
        .unwrap();
        write_files(
            &d,
            &device_pattern_files(BUILD_UPS, skbase::built_in_build_ups()).unwrap(),
        )
        .unwrap();
        let (lists, notes) = base_in(std::slice::from_ref(&d));
        assert!(lists.is_none());
        assert!(
            notes.iter().all(|n| n.outcome == Outcome::Same),
            "{notes:?}"
        );
        assert_eq!(
            notes.len(),
            skbase::built_in_materials().len() + skbase::built_in_build_ups().len()
        );
        // a better λ of a built-in material, a new material and a new
        // build-up of it
        let eps = skbase::built_in_materials()
            .iter()
            .find(|m| m.id == "eps-70f")
            .unwrap();
        let mut better = eps.to_file();
        better.lambda = 0.031;
        better.source = "list výrobcu".into();
        let mut new = eps.to_file();
        new.id = "eps-test".into();
        new.name = "EPS skúšobný".into();
        let wall = skbase::built_in_build_ups()
            .iter()
            .find(|t| t.id == "OBV-300-EPS150")
            .unwrap();
        let mut up = wall.to_file();
        up.id = "OBV-TEST".into();
        up.name = "Obvodová – skúšobná".into();
        up.layers[1].material = "eps-test".into();
        // left out: a renamed built-in, a new one named as another, a
        // build-up of no known material, one turned into a floor
        let mut renamed = eps.to_file();
        renamed.name = "EPS iný".into();
        let mut twin = eps.to_file();
        twin.id = "eps-twin".into();
        let mut unknown = wall.to_file();
        unknown.id = "OBV-UNKNOWN".into();
        unknown.name = "Obvodová – neznáma".into();
        unknown.layers[0].material = "nic".into();
        let mut floor = wall.to_file();
        floor.usage = creabim_core::AssemblyUse::Floor;
        floor.layers[0].mm = 7.0;
        let e = temp("base-hand");
        let put = |rel: &str, v: String| write_files(&e, &[(rel.to_string(), v)]).unwrap();
        put(
            "materialy/eps-70f.json",
            serde_json::to_string(&better).unwrap(),
        );
        put(
            "materialy/eps-test.json",
            serde_json::to_string(&new).unwrap(),
        );
        put("skladby/OBV-TEST.json", serde_json::to_string(&up).unwrap());
        let (lists, notes) = base_in(std::slice::from_ref(&e));
        let (m, u) = lists.unwrap();
        assert_eq!(m.iter().find(|x| x.id == "eps-70f").unwrap().lambda, 0.031);
        assert_eq!(m.last().unwrap().id, "eps-test");
        assert_eq!(u.last().unwrap().id, "OBV-TEST");
        assert_eq!(m.len(), skbase::built_in_materials().len() + 1);
        assert!(
            notes
                .iter()
                .all(|n| !matches!(n.outcome, Outcome::Rejected(_))),
            "{notes:?}"
        );
        let f = temp("base-bad");
        let put = |rel: &str, v: String| write_files(&f, &[(rel.to_string(), v)]).unwrap();
        put(
            "materialy/renamed.json",
            serde_json::to_string(&renamed).unwrap(),
        );
        put("materialy/twin.json", serde_json::to_string(&twin).unwrap());
        put(
            "skladby/unknown.json",
            serde_json::to_string(&unknown).unwrap(),
        );
        put("skladby/floor.json", serde_json::to_string(&floor).unwrap());
        let (lists, notes) = base_in(std::slice::from_ref(&f));
        assert!(lists.is_none(), "{notes:?}");
        let rejected = notes
            .iter()
            .filter(|n| matches!(n.outcome, Outcome::Rejected(_)))
            .count();
        assert_eq!(rejected, 4, "{notes:?}");
        for x in [d, e, f] {
            let _ = std::fs::remove_dir_all(&x);
        }
    }

    /// An object added to the library (from a maker's IFC file) is a file
    /// of its own: read back as added at the next start, never touched by
    /// the program's writing of its own items, the earlier one kept when
    /// it is added again changed, refused where unsound.
    #[test]
    fn an_object_added_to_the_library_stays_and_reads_back() {
        let _one = own_library();
        use creabim_core::objects::CatalogueObject;
        let d = temp("added");
        write_built_in(&d, "build-1").unwrap();
        let mut c = creabim_core::catalogue::starter("starter/washbasin").unwrap();
        c.key = format!("{OBJECT_PREFIX}ifc-maker-a-umyvadlo-60");
        c.object.catalogue = Some(c.key.clone());
        c.source = "Maker A; IFC súbor výrobcu maker-a.ifc".into();
        let path = d.join("objekty").join("ifc-maker-a-umyvadlo-60.json");
        assert_eq!(add_object(&d, &c), Ok(Added::New(path.clone())));
        assert_eq!(add_object(&d, &c), Ok(Added::Same(path.clone())));
        // the program's next build writes its own items, leaves this one
        let w = write_built_in(&d, "build-2").unwrap();
        assert_eq!(w.removed, 0, "{w:?}");
        assert!(path.exists());
        let (found, notes) = load(
            OBJECTS,
            std::slice::from_ref(&d),
            |c: &CatalogueObject| c.check_library(),
            |c: &CatalogueObject| &c.key,
        );
        assert!(
            !notes
                .iter()
                .any(|n| matches!(n.outcome, Outcome::Rejected(_))),
            "{notes:?}"
        );
        let (merged, notes) = merge_objects(creabim_core::catalogue::built_in_starters(), found);
        let added: Vec<_> = notes
            .iter()
            .filter(|n| n.outcome == Outcome::Added)
            .collect();
        assert_eq!(added.len(), 1, "{notes:?}");
        assert_eq!(added[0].id, c.key);
        assert!(merged.unwrap().contains(&c));
        // added again changed: the earlier file kept beside it, not read
        let mut wider = c.clone();
        wider.name = "Umývadlo 60 (nové)".into();
        assert_eq!(add_object(&d, &wider), Ok(Added::Replaced(path.clone())));
        assert!(d
            .join("objekty")
            .join("ifc-maker-a-umyvadlo-60.json.predtym")
            .exists());
        let (found, _) = load(
            OBJECTS,
            std::slice::from_ref(&d),
            |c: &CatalogueObject| c.check_library(),
            |c: &CatalogueObject| &c.key,
        );
        assert_eq!(found.iter().filter(|f| f.0.key == c.key).count(), 1);
        // refused: no source, a built-in object's file, a key of its own
        let mut bare = c.clone();
        bare.source.clear();
        assert!(add_object(&d, &bare).is_err());
        let mut built = c.clone();
        built.key = format!("{OBJECT_PREFIX}washbasin");
        assert!(add_object(&d, &built).is_err());
        let mut odd = c.clone();
        odd.key = "kniznica/../x".into();
        assert!(add_object(&d, &odd).is_err());
        odd.key = "starter/washbasin".into();
        assert!(add_object(&d, &odd).is_err());
        let _ = std::fs::remove_dir_all(&d);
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
    fn the_built_in_items_are_written_once_and_hand_changes_kept() {
        let d = temp("own");
        let files = vec![
            ("potrubia/A.json".to_string(), "a1".to_string()),
            ("objekty/b.json".to_string(), "b1".to_string()),
            ("systemy/C.json".to_string(), "c1".to_string()),
        ];
        let w = write_built_in_files(&d, &files, "").unwrap();
        assert_eq!((w.items, w.written, w.kept, w.removed), (3, 3, 0, 0));
        assert_eq!(
            std::fs::read_to_string(d.join("objekty/b.json")).unwrap(),
            "b1"
        );
        // nothing to do the next time
        let w = write_built_in_files(&d, &files, "").unwrap();
        assert_eq!((w.written, w.kept, w.removed), (0, 0, 0));
        // changed by hand: kept now and after a correction of the program
        std::fs::write(d.join("potrubia/A.json"), "a-by-hand").unwrap();
        let w = write_built_in_files(&d, &files, "").unwrap();
        assert_eq!(
            (w.written, w.kept),
            (0, 0),
            "as recorded: not even looked at"
        );
        let mut next = files.clone();
        next[0].1 = "a2".into();
        // a correction of the program reaches an unchanged file
        next[1].1 = "b2".into();
        // an item the program no longer has goes with its unchanged file
        next.remove(2);
        // a file put in by hand with a built-in item's name stays
        std::fs::write(d.join("potrubia/D.json"), "mine").unwrap();
        next.push(("potrubia/D.json".to_string(), "d1".to_string()));
        let w = write_built_in_files(&d, &next, "").unwrap();
        assert_eq!((w.written, w.kept, w.removed), (1, 2, 1));
        assert_eq!(
            std::fs::read_to_string(d.join("potrubia/A.json")).unwrap(),
            "a-by-hand"
        );
        assert_eq!(
            std::fs::read_to_string(d.join("objekty/b.json")).unwrap(),
            "b2"
        );
        assert_eq!(
            std::fs::read_to_string(d.join("potrubia/D.json")).unwrap(),
            "mine"
        );
        assert!(!d.join("systemy/C.json").exists());
        // deleted: written again (the item is still built in)
        std::fs::remove_file(d.join("objekty/b.json")).unwrap();
        let w = write_built_in_files(&d, &next, "").unwrap();
        assert_eq!(w.written, 1);
        // a record naming a file elsewhere removes nothing
        let outside = d.join("outside.json");
        std::fs::write(&outside, "x").unwrap();
        let rec = std::fs::read_to_string(d.join(WRITTEN)).unwrap();
        std::fs::write(
            d.join(WRITTEN),
            format!(
                "{rec}../outside.json\t{}\nobjekty/../outside.json\t{}\n",
                check_sum(b"x"),
                check_sum(b"x")
            ),
        )
        .unwrap();
        write_built_in_files(&d, &next, "").unwrap();
        assert!(outside.exists());
        // no temporary file left
        let left: Vec<_> = std::fs::read_dir(d.join("potrubia"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".zapisuje-sa"))
            .collect();
        assert!(left.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_library_written_by_the_program_reads_back_as_built_in() {
        let _one = own_library();
        let d = temp("all");
        let w = write_built_in(&d, "build-1").unwrap();
        assert_eq!(w.written, w.items);
        assert!(w.items > 200, "{w:?}");
        // the same build the next time: the files only looked at
        assert_eq!(up_to_date(&d, "build-1").map(|o| o.len()), Some(w.items));
        assert_eq!(up_to_date(&d, "build-2"), None);
        assert_eq!(up_to_date(&d, ""), None);
        let again = write_built_in(&d, "build-1").unwrap();
        assert_eq!((again.items, again.written), (w.items, 0));
        std::fs::remove_file(d.join("potrubia/HERZ.json")).unwrap();
        assert_eq!(up_to_date(&d, "build-1"), None);
        assert_eq!(write_built_in(&d, "build-1").unwrap().written, 1);
        // unchanged files are not read again: each the same as built-in
        let dirs = vec![d.clone()];
        let (found, notes) = load_devices::<crate::circpump::CircPump>(PUMPS, &dirs);
        assert!(found.is_empty());
        assert_eq!(notes.len(), crate::circpump::PUMPS.len());
        assert!(notes.iter().all(|n| n.outcome == Outcome::Same));
        let (found, notes) = load(
            OBJECTS,
            &dirs,
            |c: &creabim_core::objects::CatalogueObject| c.check_library(),
            |c: &creabim_core::objects::CatalogueObject| &c.key,
        );
        assert!(found.is_empty());
        let keys: Vec<&str> = notes.iter().map(|n| n.id.as_str()).collect();
        for c in creabim_core::catalogue::built_in_starters() {
            assert!(keys.contains(&c.key.as_str()), "{}", c.key);
        }
        // one changed by hand is read
        let herz = d.join(VALVES).join("HM-REGULUX.json");
        let text = std::fs::read_to_string(&herz).unwrap();
        std::fs::write(&herz, format!("{text}\n")).unwrap();
        let (found, notes) = load_devices::<crate::herzvalves::HerzValve>(VALVES, &dirs);
        assert_eq!(found.len(), 1);
        assert_eq!(notes.len(), crate::herzvalves::HERZ_VALVES.len() - 1);
        // the rest of the checks read every file
        *OWN.lock().unwrap() = None;
        std::fs::write(&herz, text).unwrap();
        let dirs = vec![d.clone()];
        use crate::pipe_types::{self as pt, PipeType};
        let (found, notes) = load(PIPE_TYPES, &dirs, PipeType::check, |t: &PipeType| &t.id);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(found.len(), pt::built_in().len());
        let (merged, notes) = pt::merge(pt::built_in(), found);
        assert!(merged.is_none());
        assert!(
            notes.iter().all(|n| n.outcome == Outcome::Same),
            "{notes:?}"
        );
        let (found, notes) = load(
            OBJECTS,
            &dirs,
            |c: &creabim_core::objects::CatalogueObject| c.check_library(),
            |c: &creabim_core::objects::CatalogueObject| &c.key,
        );
        assert!(notes.is_empty(), "{notes:?}");
        let built_in = creabim_core::catalogue::built_in_starters();
        assert_eq!(found.len(), built_in.len());
        let (merged, notes) = merge_objects(built_in, found);
        assert!(merged.is_none());
        assert!(
            notes.iter().all(|n| n.outcome == Outcome::Same),
            "{notes:?}"
        );
        fn same<T: Device>(category: &str, built_in: &[T], dirs: &[PathBuf]) {
            let (found, notes) = load_devices::<T>(category, dirs);
            assert!(notes.is_empty(), "{category}: {notes:?}");
            assert_eq!(found.len(), built_in.len(), "{category}");
            let (merged, notes) = merge_devices(category, built_in, found);
            assert!(merged.is_none(), "{category}");
            assert!(
                notes.iter().all(|n| n.outcome == Outcome::Same),
                "{notes:?}"
            );
        }
        use crate::{circpump, extractfans as xf};
        same(SYSTEMS, creabim_core::mep::SYSTEMS, &dirs);
        same(
            RADIATORS,
            creabim_core::catalogue::radiators::built_in_ranges(),
            &dirs,
        );
        same(VALVES, crate::herzvalves::HERZ_VALVES, &dirs);
        same(PUMPS, circpump::PUMPS, &dirs);
        same(DRAIN_PARTS, crate::drainacc::PRODUCTS, &dirs);
        same(FANS, xf::FANS, &dirs);
        same(AIR_VALVES, xf::VALVES, &dirs);
        same(AIR_OUTLETS, xf::OUTLETS, &dirs);
        same(
            TOWELS,
            creabim_core::catalogue::towels::built_in_ranges(),
            &dirs,
        );
        same(INSULATION, crate::pipeinsul::built_in(), &dirs);
        same(
            MANIFOLDS,
            creabim_core::catalogue::ufhmanifold::built_in_ranges(),
            &dirs,
        );
        let hr = crate::recuperation::built_in_catalogue();
        same(HR_UNITS, &hr.units, &dirs);
        same(HR_ROOM_UNITS, &hr.room_units, &dirs);
        same(HR_PARTS, &hr.items, &dirs);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_device_patterns_read_back_the_same() {
        use crate::{circpump, extractfans as xf};
        pattern_round_trip(PUMPS, circpump::PUMPS);
        pattern_round_trip(DRAIN_PARTS, crate::drainacc::PRODUCTS);
        pattern_round_trip(SYSTEMS, creabim_core::mep::SYSTEMS);
        pattern_round_trip(VALVES, crate::herzvalves::HERZ_VALVES);
        pattern_round_trip(
            RADIATORS,
            creabim_core::catalogue::radiators::built_in_ranges(),
        );
        pattern_round_trip(FANS, xf::FANS);
        pattern_round_trip(AIR_VALVES, xf::VALVES);
        pattern_round_trip(AIR_OUTLETS, xf::OUTLETS);
        let hr = crate::recuperation::built_in_catalogue();
        pattern_round_trip(TOWELS, creabim_core::catalogue::towels::built_in_ranges());
        pattern_round_trip(INSULATION, crate::pipeinsul::built_in());
        pattern_round_trip(
            MANIFOLDS,
            creabim_core::catalogue::ufhmanifold::built_in_ranges(),
        );
        pattern_round_trip(HR_UNITS, &hr.units);
        pattern_round_trip(HR_ROOM_UNITS, &hr.room_units);
        pattern_round_trip(HR_PARTS, &hr.items);
    }

    #[test]
    fn a_heat_recovery_unit_keeps_its_series_size_and_spigots() {
        use crate::recuperation::{built_in_catalogue, Item, RoomUnit, Unit};
        let hr = built_in_catalogue();
        let old = &hr.units[0];
        let mut u = old.clone();
        u.price = Some(1.0);
        u.source = "a newer price list".into();
        assert!(Unit::from_file(u.clone()).is_ok());
        assert!(u.keeps(old).is_ok());
        assert!(!u.same(old));
        let mut v = old.clone();
        v.source = "other".into();
        assert!(v.same(old));
        let mut w = u.clone();
        w.series = "Slim-X".into();
        assert!(w.keeps(old).is_err());
        let mut w = u.clone();
        w.size[0] += 0.01;
        assert!(w.keeps(old).is_err());
        let mut w = u.clone();
        w.source = " ".into();
        assert!(Unit::from_file(w).is_err());
        let mut w = u.clone();
        w.q_max = -1.0;
        assert!(Unit::from_file(w).is_err());
        let r = &hr.room_units[0];
        let mut x = r.clone();
        x.hole += 0.01;
        assert!(x.keeps(r).is_err());
        let i = &hr.items[0];
        let mut y = i.clone();
        y.unit = "m".into();
        assert!(y.keeps(i).is_err());
        y.unit = i.unit.clone();
        y.price = Some(2.0);
        assert!(Item::from_file(y.clone()).is_ok() && y.keeps(i).is_ok());
        let _ = RoomUnit::from_file(r.clone()).unwrap();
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
