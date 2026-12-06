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
    if id.is_empty() || id.chars().count() > 32 {
        return Err("the code must have 1 to 32 characters".into());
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
