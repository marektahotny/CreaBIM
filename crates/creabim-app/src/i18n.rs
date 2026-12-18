//! The interface's language: English as written in the code, or a
//! translation from `i18n/<lang>.json` beside this crate's sources.
//!
//! The English text is the key, as in gettext: `t("Wall")` gives "Stena" in
//! Slovak and "Wall" when there is no translation for it, so untranslated
//! text still reads. The language is process-wide, picked once from the
//! settings and changed from *View › Language*. Tests run in English.
//!
//! Most text reaches the screen through the web panes as JSON, so
//! [`translate_json`] translates a pane's whole state on its way out
//! ([`crate::webui::WebUi::send`]); menus translate their items as they are
//! built ([`crate::ui_model::Item`]).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// A language the interface can speak.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Sk,
    Cs,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::Sk, Lang::Cs, Lang::En];

    pub fn id(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Sk => "sk",
            Lang::Cs => "cs",
        }
    }

    /// The language's own name, so it can be found whatever is showing.
    pub fn label(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Sk => "Slovenčina",
            Lang::Cs => "Čeština",
        }
    }

    pub fn from_id(id: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.id() == id)
    }

    fn source(self) -> &'static str {
        match self {
            Lang::En => "{}",
            Lang::Sk => include_str!("../i18n/sk.json"),
            Lang::Cs => include_str!("../i18n/cs.json"),
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

/// The language now in use.
pub fn lang() -> Lang {
    match LANG.load(Ordering::Relaxed) {
        1 => Lang::Sk,
        2 => Lang::Cs,
        _ => Lang::En,
    }
}

/// `v` to `decimals` places, with the decimal comma Slovak and Czech
/// write.
pub fn num(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    match lang() {
        Lang::En => s,
        _ => s.replace('.', ","),
    }
}

/// Speak `l` from now on. Text already on screen follows on the next frame.
pub fn set_lang(l: Lang) {
    let n = match l {
        Lang::En => 0,
        Lang::Sk => 1,
        Lang::Cs => 2,
    };
    LANG.store(n, Ordering::Relaxed);
}

type Table = HashMap<&'static str, &'static str>;

/// A language's table, read once. A broken file gives an empty table (and
/// English text), never a failure: a test checks that every file parses.
fn table(l: Lang) -> &'static Table {
    static TABLES: [OnceLock<Table>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];
    let i = l as usize;
    TABLES[i].get_or_init(|| parse(l.source()).unwrap_or_default())
}

fn parse(src: &'static str) -> Result<Table, serde_json::Error> {
    let map: HashMap<String, String> = serde_json::from_str(src)?;
    // read once per process and kept to the end: leaking is the point
    Ok(map
        .into_iter()
        .filter(|(k, v)| !k.starts_with("//") && !v.is_empty())
        .map(|(k, v)| {
            (
                &*Box::leak(k.into_boxed_str()),
                &*Box::leak(v.into_boxed_str()),
            )
        })
        .collect())
}

/// `english` in the interface's language.
pub fn t(english: &str) -> &str {
    lookup(lang(), english)
        .or_else(|| lookup(lang(), plain(english)))
        .unwrap_or(plain(english))
}

/// The separator of a key that says where its text is used, as gettext's
/// msgctxt: `level\u{4}Elevation` is a level's height, shown as
/// `Elevation` in English, while `Elevation` alone is the kind of view.
pub const CONTEXT: char = '\u{4}';

/// `english` without the context a key may start with.
pub fn plain(english: &str) -> &str {
    english.rsplit(CONTEXT).next().unwrap_or(english)
}

/// `english` in the interface's language, as an owned string. Text built
/// at run time is found too: joined paths such as `Create › Wall` part by
/// part, counts such as `640 elements` by the table's `{} elements`, and a
/// `Label: value` pair by its parts.
pub fn tr(english: &str) -> String {
    let l = lang();
    if l == Lang::En {
        return plain(english).to_string();
    }
    translated(l, english)
        .or_else(|| translated(l, plain(english)))
        .unwrap_or_else(|| plain(english).to_string())
}

/// `english` in Slovak whatever the interface's language: the reports
/// of the decree are Slovak.
pub fn to_slovak(english: &str) -> String {
    translated(Lang::Sk, english)
        .or_else(|| translated(Lang::Sk, plain(english)))
        .unwrap_or_else(|| plain(english).to_string())
}

fn translated(l: Lang, english: &str) -> Option<String> {
    if let Some(s) = lookup(l, english) {
        return Some(s.to_string());
    }
    if english.contains(" › ") {
        let parts: Vec<String> = english
            .split(" › ")
            .map(|p| translated(l, p).unwrap_or_else(|| p.to_string()))
            .collect();
        return Some(parts.join(" › "));
    }
    if let Some(s) = with_numbers(l, english) {
        return Some(s);
    }
    if let Some(s) = with_pattern(l, english) {
        return Some(s);
    }
    // a list made at run time, such as the objects a check found: each
    // item on its own
    if english.contains("; ") {
        let parts: Vec<Option<String>> = english.split("; ").map(|p| translated(l, p)).collect();
        if parts.iter().any(Option::is_some) {
            return Some(
                english
                    .split("; ")
                    .zip(parts)
                    .map(|(p, t)| t.unwrap_or_else(|| p.to_string()))
                    .collect::<Vec<_>>()
                    .join("; "),
            );
        }
    }
    if let Some((head, rest)) = english.split_once(": ") {
        let h = lookup(l, head);
        let r = translated(l, rest);
        if h.is_some() || r.is_some() {
            return Some(format!(
                "{}: {}",
                h.unwrap_or(head),
                r.as_deref().unwrap_or(rest)
            ));
        }
    }
    None
}

/// `640 elements` by the table's `{} elements`: each number taken out,
/// looked up as `{}`, and put back in order.
fn with_numbers(l: Lang, english: &str) -> Option<String> {
    let mut key = String::with_capacity(english.len());
    let mut nums = vec![];
    let mut chars = english.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c.is_ascii_digit() {
            let mut end = i + 1;
            while let Some(&(j, d)) = chars.peek() {
                let decimal =
                    d == '.' && english[j + 1..].starts_with(|x: char| x.is_ascii_digit());
                if d.is_ascii_digit() || decimal {
                    end = j + d.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            nums.push(&english[i..end]);
            key.push_str("{}");
        } else {
            key.push(c);
        }
    }
    if nums.is_empty() {
        return None;
    }
    let pattern = lookup(l, &key)?;
    let mut out = String::with_capacity(pattern.len() + 8);
    let mut nums = nums.into_iter();
    let mut rest = pattern;
    while let Some(at) = rest.find("{}") {
        out.push_str(&rest[..at]);
        out.push_str(nums.next().unwrap_or("{}"));
        rest = &rest[at + 2..];
    }
    out.push_str(rest);
    Some(out)
}

/// A key with places for text, as written in the code's `format!`:
/// `Aligned {name} to the reference.` The literal pieces between the
/// places, the places themselves, and the translation.
struct Pattern {
    pieces: Vec<&'static str>,
    places: Vec<&'static str>,
    value: &'static str,
    weight: usize,
}

/// Splits `text` at each `{…}` place: the pieces around them and the places.
fn split_places(text: &'static str) -> (Vec<&'static str>, Vec<&'static str>) {
    let mut pieces = vec![];
    let mut places = vec![];
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(len) = rest[open..].find('}') else {
            break;
        };
        pieces.push(&rest[..open]);
        places.push(&rest[open..open + len + 1]);
        rest = &rest[open + len + 1..];
    }
    pieces.push(rest);
    (pieces, places)
}

/// The table's keys with places in them, read once per language. A key
/// needs some words of its own, so `{}: {}` does not catch everything.
fn patterns(l: Lang) -> &'static [Pattern] {
    static PATTERNS: [OnceLock<Vec<Pattern>>; 3] =
        [OnceLock::new(), OnceLock::new(), OnceLock::new()];
    PATTERNS[l as usize].get_or_init(|| {
        let mut out: Vec<Pattern> = table(l)
            .iter()
            .filter(|(k, _)| k.contains('{') && !k.contains("{{"))
            .filter_map(|(k, v)| {
                let (pieces, places) = split_places(k);
                let weight: usize = pieces
                    .iter()
                    .map(|p| p.chars().filter(|c| c.is_alphabetic()).count())
                    .sum();
                (!places.is_empty() && weight >= 4).then_some(Pattern {
                    pieces,
                    places,
                    value: v,
                    weight,
                })
            })
            .collect();
        // the most specific first: more words of its own, then longer
        out.sort_by(|a, b| {
            b.weight
                .cmp(&a.weight)
                .then(b.pieces.len().cmp(&a.pieces.len()))
        });
        out
    })
}

/// The text put in each place when `english` was made from `p`, if it was.
fn fill(p: &Pattern, english: &str) -> Option<Vec<String>> {
    let first = p.pieces[0];
    let last = p.pieces[p.pieces.len() - 1];
    let body = english.strip_prefix(first)?;
    let body = body.strip_suffix(last)?;
    let mut rest = body;
    let mut got = Vec::with_capacity(p.places.len());
    // a place may be empty: `element{}` is `element` or `elements`
    for piece in &p.pieces[1..p.pieces.len() - 1] {
        let at = rest.find(piece)?;
        got.push(rest[..at].to_string());
        rest = &rest[at + piece.len()..];
    }
    got.push(rest.to_string());
    Some(got)
}

/// Text made at run time from a `format!` key with named or unnamed
/// places: the places' text is taken out of `english`, translated where it
/// can be, and put in the translation's same places.
fn with_pattern(l: Lang, english: &str) -> Option<String> {
    use std::sync::Mutex;
    type Cache = Option<(Lang, HashMap<String, Option<String>>)>;
    static CACHE: Mutex<Cache> = Mutex::new(None);
    if let Ok(c) = CACHE.lock() {
        if let Some((cl, map)) = c.as_ref() {
            if *cl == l {
                if let Some(hit) = map.get(english) {
                    return hit.clone();
                }
            }
        }
    }
    // looked up with the cache let go: the places' text is translated by
    // the same way in
    let found = pattern_lookup(l, english);
    if let Ok(mut c) = CACHE.lock() {
        let entry = c.get_or_insert_with(|| (l, HashMap::new()));
        if entry.0 != l || entry.1.len() > 20_000 {
            *entry = (l, HashMap::new());
        }
        entry.1.insert(english.to_string(), found.clone());
    }
    found
}

fn pattern_lookup(l: Lang, english: &str) -> Option<String> {
    // a key's own words must be at least a third of the text's, or a short key
    // such as `{} {} with {}` catches whole sentences and leaves them half
    // translated ("Shaded, s edges")
    let letters = english.chars().filter(|c| c.is_alphabetic()).count();
    let p = patterns(l)
        .iter()
        // a key with many words of its own is specific enough whatever
        // fills its places: a status listing several objects by name
        .filter(|p| p.weight * 3 >= letters || p.weight >= 20)
        .find_map(|p| fill(p, english).map(|g| (p, g)))?;
    let (p, got) = p;
    let got: Vec<String> = got
        .into_iter()
        .map(|g| translated(l, &g).unwrap_or(g))
        .collect();
    let mut out = String::with_capacity(p.value.len() + 16);
    let mut rest = p.value;
    let mut next = 0;
    while let Some(open) = rest.find('{') {
        let Some(len) = rest[open..].find('}') else {
            break;
        };
        let place = &rest[open..open + len + 1];
        out.push_str(&rest[..open]);
        // a named place by its name, `{}` in order, `{2}` as the key's
        // third `{}` (for a translation that drops or reorders them)
        let unnamed = |n: usize| {
            p.places
                .iter()
                .enumerate()
                .filter(|(_, x)| **x == "{}")
                .nth(n)
                .map(|(i, _)| i)
        };
        let numbered = place[1..place.len() - 1].parse::<usize>().ok();
        let i = if let (Some(n), false) = (numbered, p.places.contains(&place)) {
            unnamed(n)
        } else if place == "{}" {
            next += 1;
            unnamed(next - 1)
        } else {
            p.places.iter().position(|x| *x == place)
        };
        match i.and_then(|i| got.get(i)) {
            Some(g) => out.push_str(g),
            None => out.push_str(place),
        }
        rest = &rest[open + len + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// A widget's text in the interface's language. Plain text is translated;
/// styled text is left as it was built.
pub fn tw(text: impl Into<eframe::egui::WidgetText>) -> eframe::egui::WidgetText {
    match text.into() {
        eframe::egui::WidgetText::Text(s) => tr(&s).into(),
        w => w,
    }
}

fn lookup(l: Lang, english: &str) -> Option<&'static str> {
    if l == Lang::En || english.is_empty() {
        return None;
    }
    table(l).get(english).copied()
}

/// The text written into the pages themselves (`ui/app.js`, as `T("…")`),
/// sent with each state as `window.I18N`. A test keeps it in step with
/// the page.
const PAGE_TEXTS: &[&str] = &[
    "About, updates, settings and exit",
    "Back",
    "Cancel",
    "Cancel: back to the project (Esc)",
    "Click to enlarge",
    "Close (F1 or Esc)",
    "Collapse every group",
    "Coming soon",
    "Contents",
    "Couldn't save {}",
    "Create",
    "Don't save",
    "Don't save: close and let the changes go",
    "Enter run",
    "Esc close",
    "Esc to close",
    "Expand every group",
    "Find views and elements",
    "Help",
    "More",
    "Nothing found",
    "Nothing matches.",
    "Pick a page, or search the guide above.",
    "Read more in the guide",
    "Save",
    "Save as…",
    "Save your new project before closing?",
    "Save {} before closing?",
    "Save, then close (Enter)",
    "Saved",
    "Saved.",
    "Saving…",
    "Search the guide",
    "Type a command, a tool or a view",
    "View",
    "Your changes are still open. Nothing was lost.",
    "back",
    "for",
    "menu",
    "opens the page about the tool you are using.",
    "page",
    "pages",
    "save",
    "{} more option that doesn't fit here",
    "{} more options that don't fit here",
    "↑↓ choose",
];

/// The page's own texts in the interface's language, as a JSON object;
/// empty in English.
pub fn page_table() -> String {
    // made once for each language: every pane's state carries it, every
    // frame (George 2026-12-03: "rýchlosť")
    static MADE: std::sync::Mutex<Vec<(Lang, String)>> = std::sync::Mutex::new(Vec::new());
    let l = lang();
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, t)) = made.iter().find(|(m, _)| *m == l) {
        return t.clone();
    }
    let map: serde_json::Map<String, serde_json::Value> = PAGE_TEXTS
        .iter()
        .filter_map(|k| lookup(l, k).map(|v| (k.to_string(), v.into())))
        .collect();
    let t = serde_json::Value::Object(map).to_string();
    made.push((l, t.clone()));
    t
}

/// The keys of a pane's state whose text is read by people.
const TEXT_KEYS: [&str; 11] = [
    "label",
    "message",
    "samples_title",
    "hint",
    "name",
    "title",
    "text",
    "placeholder",
    "header",
    "note",
    "section",
];

/// Translate every piece of text in a pane's state, in place.
pub fn translate_json(v: &mut serde_json::Value) {
    if lang() == Lang::En {
        return;
    }
    walk(v);
}

fn walk(v: &mut serde_json::Value) {
    use serde_json::Value;
    match v {
        Value::Object(map) => {
            // a menu button shows its value as its caption; elsewhere a value
            // is what was typed, and stays as it was
            let menu = map.get("kind").and_then(Value::as_str) == Some("menu");
            for (k, val) in map.iter_mut() {
                match val {
                    Value::String(s)
                        if TEXT_KEYS.contains(&k.as_str()) || (menu && k == "value") =>
                    {
                        let out = tr(s);
                        if out != *s {
                            *s = out;
                        }
                    }
                    _ => walk(val),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(walk),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_type_picked_in_slovak_or_czech_is_found_again() {
        use creabim_core::roomtype::RoomType;
        for l in [Lang::Sk, Lang::Cs] {
            for t in RoomType::ALL {
                if t == RoomType::Other {
                    continue;
                }
                let text = lookup(l, t.label()).unwrap_or(t.label());
                assert_eq!(RoomType::find(text), Some(t), "{l:?}: {text}");
            }
        }
    }

    #[test]
    fn every_language_file_parses() {
        for l in Lang::ALL {
            parse(l.source()).unwrap_or_else(|e| panic!("i18n/{}.json: {e}", l.id()));
        }
    }

    #[test]
    fn english_is_the_key_and_the_fallback() {
        assert_eq!(lookup(Lang::En, "Wall"), None);
        assert_eq!(lookup(Lang::Sk, "Wall"), Some("Stena"));
        assert_eq!(lookup(Lang::Cs, "Wall"), Some("Stěna"));
        assert_eq!(lookup(Lang::Sk, "No such text, surely"), None);
    }

    #[test]
    fn a_status_listing_objects_is_translated_item_by_item() {
        let msg = "4 objects are in the way (selected): Sink unit 1000 (1. NP) stands in window O-04; \
                   Single bed 900 (1. NP) stands in window O-06; Desk 1400 (1. NP) stands in window O-06; \
                   Desk 1400 (1. NP) is in door D01's swing.";
        assert_eq!(
            tr_in(Lang::Sk, msg),
            "Prekážajúce objekty (4, vybrané): Drezová skrinka 1000 (1. NP) stojí v okne O-04; \
             Jednolôžko 900 (1. NP) stojí v okne O-06; Písací stôl 1400 (1. NP) stojí v okne O-06; \
             Písací stôl 1400 (1. NP) zasahuje do otvárania dverí D01."
        );
    }

    fn tr_in(l: Lang, english: &str) -> String {
        translated(l, english).unwrap_or_else(|| english.to_string())
    }

    #[test]
    fn counts_and_pairs_are_found_by_their_parts() {
        assert_eq!(
            translated(Lang::Sk, "640 elements").as_deref(),
            Some("640 prvkov")
        );
        assert_eq!(
            translated(Lang::Sk, "View: Wall").as_deref(),
            Some("Pohľad: Stena")
        );
        assert_eq!(translated(Lang::Sk, "No such text 12"), None);
    }

    #[test]
    fn text_made_from_a_format_key_is_found() {
        assert_eq!(
            translated(Lang::Sk, "Thickness 200 mm, from its layers").as_deref(),
            Some("Hrúbka 200 mm, zo súvrstvia")
        );
    }

    #[test]
    fn the_assembly_editor_core_note_is_slovak() {
        // George 2026-11-20: it read "Jadro: layer 3 (orange). Layers run…"
        assert_eq!(
            translated(Lang::Sk, "Core: layer 3 (orange).").as_deref(),
            Some("Jadro: vrstva 3 (oranžová).")
        );
        assert_eq!(
            translated(Lang::Sk, "Core: layers 2–3 (orange).").as_deref(),
            Some("Jadro: vrstvy 2–3 (oranžové).")
        );
        assert_eq!(
            translated(
                Lang::Sk,
                "Layers run from the exterior face to the interior."
            )
            .as_deref(),
            Some("Vrstvy idú od vonkajšej plochy po vnútornú.")
        );
    }

    #[test]
    fn a_key_with_a_context_reads_plain_in_english() {
        assert_eq!(plain("level\u{4}Elevation"), "Elevation");
        assert_eq!(
            translated(Lang::Sk, "level\u{4}Elevation").as_deref(),
            Some("Úroveň")
        );
        assert_eq!(translated(Lang::Sk, "Elevation").as_deref(), Some("Pohľad"));
    }

    #[test]
    fn languages_round_trip_by_id() {
        for l in Lang::ALL {
            assert_eq!(Lang::from_id(l.id()), Some(l));
        }
    }

    #[test]
    fn the_page_texts_are_listed_and_translated() {
        let js = include_str!("../ui/app.js");
        let mut used = vec![];
        for part in js.split("T(\"").skip(1) {
            if let Some(end) = part.find('"') {
                used.push(&part[..end]);
            }
        }
        for k in used {
            assert!(
                PAGE_TEXTS.contains(&k),
                "app.js uses T({k:?}), not in PAGE_TEXTS"
            );
        }
        let sk = parse(Lang::Sk.source()).unwrap();
        for k in PAGE_TEXTS {
            assert!(sk.contains_key(k), "no Slovak for page text {k:?}");
        }
    }

    /// The legend of the sections names each lintel kind in words
    /// (George 2026-12-15): every kind's are translated.
    #[test]
    fn lintel_kinds_in_the_legend_are_translated() {
        let sk = parse(Lang::Sk.source()).unwrap();
        let cs = parse(Lang::Cs.source()).unwrap();
        for f in creabim_core::masonry::Family::ALL {
            assert!(
                sk.contains_key(f.legend()),
                "no Slovak for {:?}",
                f.legend()
            );
            assert!(cs.contains_key(f.legend()), "no Czech for {:?}", f.legend());
        }
    }

    #[test]
    fn slovak_and_czech_cover_the_same_text() {
        // a text translated in one and not the other is easy to miss
        let sk = parse(Lang::Sk.source()).unwrap();
        let cs = parse(Lang::Cs.source()).unwrap();
        let mut missing: Vec<_> = sk.keys().filter(|k| !cs.contains_key(*k)).collect();
        missing.sort();
        assert!(
            missing.is_empty(),
            "in sk.json but not cs.json: {missing:?}"
        );
    }
}
