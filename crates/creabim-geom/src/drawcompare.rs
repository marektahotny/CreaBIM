//! What a project's drawings and tables hold, noted element by element,
//! and two such notes compared: before a change of the program and after
//! it (George 2026-12-21: "automatické porovnanie výkresov"). The
//! comparison names each drawing that changed and the elements whose
//! linework did.
//!
//! What is noted is what goes on paper: the strokes, fills and texts as a
//! view's pens, styles and overrides print them, not the items they come
//! from. A pen that starts to print thinner is a change; a drawing built
//! another way with the same lines on paper is none.

use crate::paper::{self, Anchor, Canvas, PaperMap, Stroke};
use crate::schedule::Schedule;
use creabim_core::visibility::{cutters, Category};
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The version of the notes' format: notes of another one are not compared.
pub const FORMAT: u32 = 1;

/// Everything noted of a project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub format: u32,
    /// The program that made it.
    pub version: String,
    /// Views and sheets by their ids.
    pub drawings: BTreeMap<String, Drawn>,
    /// Tables, reports and calculations: their lines by their titles.
    pub tables: BTreeMap<String, Vec<String>>,
    /// The entities of the IFC file: name and content.
    pub ifc: BTreeMap<String, Entity>,
}

/// An entity of the IFC file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub name: String,
    pub hash: String,
}

/// A view or a sheet as it prints.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Drawn {
    pub name: String,
    pub sheet: bool,
    /// What each element draws; "" what belongs to none (frames, titles).
    pub elements: BTreeMap<String, Marks>,
    /// The elements in the order they are drawn, what lies over what.
    pub order: String,
}

/// What one element draws in a drawing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Marks {
    pub name: String,
    /// Its category, English as [`Category::label`].
    pub category: String,
    /// How many strokes, fills and texts of each look it has.
    pub looks: BTreeMap<String, usize>,
    /// Of all of them with their places.
    pub hash: String,
}

/// FNV-1a: the same on every platform and in every version of Rust, as
/// notes made by two builds of the program have to agree.
#[derive(Clone, Copy)]
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn add(&mut self, s: &str) {
        // a separator no text holds, so "ab","c" is not "a","bc"
        for b in s.bytes().chain([0xff]) {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    fn text(self) -> String {
        format!("{:016x}", self.0)
    }
}

/// A text's hash, stable between builds.
pub fn hash_of<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    let mut h = Fnv::new();
    for p in parts {
        h.add(p);
    }
    h.text()
}

/// A number to `d` decimals, zero without a sign.
fn num(v: f64, d: usize) -> String {
    let s = format!("{v:.d$}");
    match s.strip_prefix('-') {
        Some(rest) if rest.bytes().all(|b| b == b'0' || b == b'.') => rest.to_string(),
        _ => s,
    }
}

fn points(pts: &[DVec2]) -> String {
    pts.iter()
        .map(|p| format!("{},{}", num(p.x, 2), num(p.y, 2)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn colour(rgb: [f32; 3]) -> String {
    rgb.map(|c| num(f64::from(c), 2)).join("/")
}

fn stroke(s: &Stroke, rgb: Option<[f32; 3]>) -> String {
    let mut out = format!("čiara {}", num(s.width, 2));
    if let Some(d) = s.dash {
        out += &format!(" prerušovaná {}/{}", num(d[0], 1), num(d[1], 1));
    }
    match rgb {
        Some(c) => out += &format!(" farba {}", colour(c)),
        None if s.gray > 0.0 => out += &format!(" sivá {}", num(s.gray, 2)),
        None => {}
    }
    out
}

/// The canvas that notes what is drawn on it, by element.
#[derive(Default)]
struct Notes {
    now: Option<ElementId>,
    marks: HashMap<Option<ElementId>, Vec<(String, String)>>,
    order: Vec<Option<ElementId>>,
}

impl Notes {
    fn put(&mut self, look: String, place: String) {
        if self.order.last() != Some(&self.now) {
            self.order.push(self.now);
        }
        self.marks.entry(self.now).or_default().push((look, place));
    }
}

impl Canvas for Notes {
    fn of_element(&mut self, id: Option<ElementId>) {
        self.now = id.filter(|i| *i != ElementId::NIL);
    }
    fn line(&mut self, pts: &[DVec2], s: Stroke) {
        self.put(stroke(&s, None), points(pts));
    }
    fn line_rgb(&mut self, pts: &[DVec2], s: Stroke, rgb: [f32; 3]) {
        self.put(stroke(&s, Some(rgb)), points(pts));
    }
    fn fill(&mut self, pts: &[DVec2], gray: f64) {
        self.put(format!("výplň sivá {}", num(gray, 2)), points(pts));
    }
    fn fill_rgb(&mut self, pts: &[DVec2], rgb: [f32; 3]) {
        self.put(format!("výplň {}", colour(rgb)), points(pts));
    }
    fn tint(&mut self, pts: &[DVec2], rgb: [f32; 3]) {
        self.put(format!("priesvitná výplň {}", colour(rgb)), points(pts));
    }
    fn text_angle(&mut self, at: DVec2, size: f64, text: &str, anchor: Anchor, angle: f64) {
        self.put(
            format!("text {} mm „{text}“", num(size, 2)),
            format!("{} {anchor:?} {}", points(&[at]), num(angle, 3)),
        );
    }
    fn styled_text(
        &mut self,
        at: DVec2,
        text: &str,
        anchor: Anchor,
        angle: f64,
        look: &crate::annotation::TextLook,
    ) {
        self.put(
            format!("text {} mm „{text}“", num(look.size, 2)),
            format!("{} {anchor:?} {} {look:?}", points(&[at]), num(angle, 3)),
        );
    }
    fn image(
        &mut self,
        lo: DVec2,
        hi: DVec2,
        clip: Option<(DVec2, DVec2)>,
        raster: &std::sync::Arc<crate::raster::Raster>,
    ) {
        let clip = clip.map_or(String::new(), |(a, b)| points(&[a, b]));
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        for b in &raster.rgba {
            h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
        self.put(
            "obrázok".into(),
            format!("{} {clip} {h:016x}", points(&[lo, hi])),
        );
    }
}

/// How the notes name elements: by id; those added while the project was
/// opened, whose ids differ each time, by kind and name.
pub struct Keys<'a> {
    model: &'a Model,
    made: HashMap<ElementId, String>,
    cutters: std::collections::HashSet<ElementId>,
}

impl<'a> Keys<'a> {
    /// `stored`: the ids that are in the project's file.
    pub fn new(model: &'a Model, stored: &std::collections::HashSet<ElementId>) -> Self {
        let mut count: HashMap<String, usize> = HashMap::new();
        let mut made = HashMap::new();
        for e in model.iter().filter(|e| !stored.contains(&e.id)) {
            let n = count.entry(e.name.clone()).or_default();
            *n += 1;
            made.insert(e.id, format!("+{} {n}", e.name));
        }
        Self {
            model,
            made,
            cutters: cutters(model),
        }
    }

    pub fn key(&self, id: ElementId) -> String {
        self.made
            .get(&id)
            .cloned()
            .unwrap_or_else(|| id.0.to_string())
    }

    fn drawn(&self, id: ElementId, sheet: bool, notes: Notes) -> Drawn {
        let mut order = Fnv::new();
        for id in &notes.order {
            order.add(&id.map_or(String::new(), |i| self.key(i)));
        }
        let elements = notes
            .marks
            .into_iter()
            .map(|(id, mut marks)| {
                marks.sort();
                let mut looks = BTreeMap::new();
                for (l, _) in &marks {
                    *looks.entry(l.clone()).or_insert(0) += 1;
                }
                let e = id.and_then(|i| self.model.get(i));
                let category = e
                    .and_then(|e| Category::of(e, &self.cutters))
                    .map_or("", Category::label);
                let m = Marks {
                    name: e.map_or(String::new(), |e| e.name.clone()),
                    category: category.to_string(),
                    looks,
                    hash: hash_of(marks.iter().flat_map(|(l, p)| [l.as_str(), p.as_str()])),
                };
                (id.map_or(String::new(), |i| self.key(i)), m)
            })
            .collect();
        let e = self.model.get(id);
        let mut name = e.map_or(String::new(), |e| e.name.clone());
        if let Some(ElementKind::Sheet(s)) = e.map(|e| &e.kind) {
            name = format!("{} {name}", s.number).trim().to_string();
        }
        Drawn {
            name,
            sheet,
            elements,
            order: order.text(),
        }
    }
}

/// Every view and every sheet of `keys`' model as it prints.
pub fn drawings(keys: &Keys) -> BTreeMap<String, Drawn> {
    let model = keys.model;
    let mut out = BTreeMap::new();
    for e in model.iter() {
        let ElementKind::View(v) = &e.kind else {
            continue;
        };
        let Some(d) = crate::section::view_drawing(model, e.id) else {
            continue;
        };
        let scale = v.paper_scale();
        let v = creabim_core::styles::resolved(model, v);
        let looks = crate::looks::Looks::for_view(model, e.id, &v);
        // laid from the model's origin: a drawing that grows on one side
        // does not move the rest of it
        let map = PaperMap {
            model: DVec2::ZERO,
            paper: DVec2::ZERO,
            scale,
        };
        let mut notes = Notes::default();
        paper::draw_looks(&mut notes, &d, &map, &looks);
        out.insert(keys.key(e.id), keys.drawn(e.id, false, notes));
    }
    // the date a sheet is printed on is no change of it
    let info = crate::sheet::SheetInfo::default();
    for (id, _) in crate::sheet::sheets(model) {
        let views =
            crate::sheet::placed_views(model, id, &mut |v| crate::section::view_drawing(model, v));
        let mut notes = Notes::default();
        crate::sheet::draw_sheet(&mut notes, model, id, &views, &info);
        out.insert(keys.key(id), keys.drawn(id, true, notes));
    }
    out
}

fn lines_of(s: &Schedule) -> Vec<String> {
    let head = s.columns.iter().map(|c| c.title.to_string()).collect();
    std::iter::once(head)
        .chain(s.rows.iter().map(|r| r.cells.clone()))
        .chain(s.above_totals.iter().cloned())
        .chain(std::iter::once(s.totals.clone()))
        .map(|c: Vec<String>| c.join(" | "))
        .collect()
}

/// The project's schedules, its take-off and its reports, line by line.
pub fn tables(model: &Model) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for s in crate::xlsx::schedules(model) {
        out.insert(
            format!("Výkaz: {}", creabim_core::words::tr(s.category.label())),
            lines_of(&s),
        );
    }
    let t = crate::takeoff::table_measured(model, &Default::default(), false);
    out.insert("Výkaz materiálov".into(), lines_of(&t.schedule));
    for r in crate::reports::Report::ALL {
        let doc = r.doc(model);
        let lines = doc.blocks.iter().map(|b| format!("{b:?}")).collect();
        out.insert(format!("Správa: {}", r.name()), lines);
    }
    let check = crate::firecheck::check(model)
        .iter()
        .map(|f| {
            [
                creabim_core::words::tr(f.step.label()),
                creabim_core::words::tr(f.verdict.label()),
                f.what.to_string(),
                f.need.to_string(),
                f.have.to_string(),
                f.article.to_string(),
            ]
            .join(" | ")
        })
        .collect();
    out.insert("Kontrola PBS".into(), check);
    out
}

/// An entity's class and arguments, by its number in the file.
type Lines<'a> = HashMap<&'a str, (&'a str, &'a str)>;

/// The entities of an IFC file (STEP) that have a GlobalId, each with all
/// it refers to down to the next element: renumbered lines are no change.
/// `own` are the ids of the model's elements; what the export makes
/// beside them (quantities, relations, parts) has a new GlobalId in each
/// file and goes by its content.
pub fn ifc_entities(step: &str, own: &BTreeSet<String>) -> BTreeMap<String, Entity> {
    let mut lines: Lines = HashMap::new();
    for l in step.lines() {
        let Some((id, rest)) = l.trim().split_once('=') else {
            continue;
        };
        let Some((class, args)) = rest.trim().split_once('(') else {
            continue;
        };
        if id.starts_with('#') {
            lines.insert(id.trim(), (class.trim(), args));
        }
    }
    let mut hashes = HashMap::new();
    let mut out = BTreeMap::new();
    let mut same: HashMap<String, usize> = HashMap::new();
    for (class, args) in lines.values() {
        let Some(guid) = guid_of(args) else { continue };
        let name = strings(args).nth(1).map(step_text).unwrap_or_default();
        let name = format!("{class} {name}").trim().to_string();
        let hash = content(class, args, &lines, own, &mut hashes);
        let key = if own.contains(guid) {
            guid.to_string()
        } else {
            let k = format!("{name} {hash}");
            let n = same.entry(k.clone()).or_default();
            *n += 1;
            format!("{k} {n}")
        };
        out.insert(key, Entity { name, hash });
    }
    out
}

/// A text of a STEP file with its letters outside ASCII (`\X2\…\X0\`).
fn step_text(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some((before, after)) = rest.split_once("\\X2\\") {
        out += before;
        let Some((hex, tail)) = after.split_once("\\X0\\") else {
            return s.to_string();
        };
        let units: Vec<u16> = hex
            .as_bytes()
            .chunks(4)
            .filter_map(|c| u16::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok())
            .collect();
        out += &String::from_utf16_lossy(&units);
        rest = tail;
    }
    out + rest
}

/// The GlobalId an entity's arguments start with.
fn guid_of(args: &str) -> Option<&str> {
    let id = args.strip_prefix('\'')?.get(..22)?;
    (args.as_bytes().get(23) == Some(&b'\'') && ElementId::from_ifc_guid(id).is_some())
        .then_some(id)
}

/// The texts in quotes among an entity's arguments.
fn strings(args: &str) -> impl Iterator<Item = &str> {
    args.split('\'').skip(1).step_by(2)
}

fn content<'a>(
    class: &str,
    args: &'a str,
    lines: &Lines<'a>,
    own: &BTreeSet<String>,
    hashes: &mut HashMap<&'a str, String>,
) -> String {
    let mut h = Fnv::new();
    h.add(class);
    let made = guid_of(args).is_some_and(|g| !own.contains(g));
    // outside quotes only: a name may well hold "#12"
    for (i, part) in args.split('\'').enumerate() {
        if i % 2 == 1 {
            // a GlobalId made for this file says nothing
            if !(made && i == 1) {
                h.add(part);
            }
            continue;
        }
        let mut rest = part;
        while let Some(at) = rest.find('#') {
            h.add(&rest[..at]);
            let end = rest[at + 1..]
                .find(|c: char| !c.is_ascii_digit())
                .map_or(rest.len(), |n| at + 1 + n);
            let id = &rest[at..end];
            rest = &rest[end..];
            let Some((class, args)) = lines.get(id).copied() else {
                continue;
            };
            if let Some(guid) = guid_of(args).filter(|g| own.contains(*g)) {
                h.add(guid);
                continue;
            }
            let inner = match hashes.get(id) {
                Some(x) => x.clone(),
                None => {
                    let x = content(class, args, lines, own, hashes);
                    hashes.insert(id, x.clone());
                    x
                }
            };
            h.add(&inner);
        }
        h.add(rest);
    }
    h.text()
}

/// How an element's drawing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    /// Drawn now, not before.
    Appeared,
    /// Drawn before, not now.
    Vanished,
    /// Other strokes, fills or texts.
    Look,
    /// The same ones elsewhere or of another shape.
    Place,
}

impl Change {
    pub fn label(self) -> &'static str {
        match self {
            Change::Appeared => "pribudlo",
            Change::Vanished => "zmizlo",
            Change::Look => "iné čiary, výplne alebo texty",
            Change::Place => "iná poloha alebo tvar",
        }
    }
}

/// A drawing that changed.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawingChange {
    pub name: String,
    pub sheet: bool,
    /// The whole drawing came or went.
    pub whole: Option<Change>,
    /// Each element that changed: its category, its name, how.
    pub elements: Vec<(Change, String, String)>,
    /// Only what lies over what changed.
    pub order_only: bool,
}

/// What two notes differ in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Differences {
    pub drawings: Vec<DrawingChange>,
    /// Each table's lines gone (false) and new (true).
    pub tables: Vec<(String, Vec<(bool, String)>)>,
    pub ifc: Vec<(Change, String)>,
}

impl Differences {
    pub fn is_empty(&self) -> bool {
        self.drawings.is_empty() && self.tables.is_empty() && self.ifc.is_empty()
    }
}

fn change_of(a: Option<&Marks>, b: Option<&Marks>) -> Option<Change> {
    match (a, b) {
        (None, Some(_)) => Some(Change::Appeared),
        (Some(_), None) => Some(Change::Vanished),
        (Some(a), Some(b)) if a.looks != b.looks => Some(Change::Look),
        (Some(a), Some(b)) if a.hash != b.hash => Some(Change::Place),
        _ => None,
    }
}

fn keys_of<'a, V>(
    a: &'a BTreeMap<String, V>,
    b: &'a BTreeMap<String, V>,
) -> impl Iterator<Item = &'a String> {
    a.keys()
        .chain(b.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
}

/// What changed from `before` to `after`.
pub fn compare(before: &Record, after: &Record) -> Result<Differences, String> {
    if before.format != after.format {
        return Err("záznamy sú z rôznych verzií porovnania, treba ich urobiť znova".into());
    }
    let mut out = Differences::default();
    for k in keys_of(&before.drawings, &after.drawings) {
        let (a, b) = (before.drawings.get(k), after.drawings.get(k));
        let Some(any) = b.or(a) else { continue };
        let mut c = DrawingChange {
            name: any.name.clone(),
            sheet: any.sheet,
            whole: None,
            elements: vec![],
            order_only: false,
        };
        match (a, b) {
            (Some(a), Some(b)) => {
                for e in keys_of(&a.elements, &b.elements) {
                    let (x, y) = (a.elements.get(e), b.elements.get(e));
                    if let (Some(how), Some(m)) = (change_of(x, y), y.or(x)) {
                        c.elements.push((how, m.category.clone(), m.name.clone()));
                    }
                }
                c.order_only = c.elements.is_empty() && a.order != b.order;
                if c.elements.is_empty() && !c.order_only && a.name == b.name {
                    continue;
                }
            }
            (None, _) => c.whole = Some(Change::Appeared),
            (_, None) => c.whole = Some(Change::Vanished),
        }
        out.drawings.push(c);
    }
    out.drawings
        .sort_by(|a, b| (a.sheet, &a.name).cmp(&(b.sheet, &b.name)));
    for k in keys_of(&before.tables, &after.tables) {
        let a = before.tables.get(k).map_or(&[][..], Vec::as_slice);
        let b = after.tables.get(k).map_or(&[][..], Vec::as_slice);
        if a != b {
            out.tables.push((k.clone(), line_changes(a, b)));
        }
    }
    for k in keys_of(&before.ifc, &after.ifc) {
        let (a, b) = (before.ifc.get(k), after.ifc.get(k));
        let how = match (a, b) {
            (None, _) => Change::Appeared,
            (_, None) => Change::Vanished,
            (Some(a), Some(b)) if a != b => Change::Look,
            _ => continue,
        };
        if let Some(e) = b.or(a) {
            out.ifc.push((how, e.name.clone()));
        }
    }
    Ok(out)
}

/// The lines only in `a` (gone) and only in `b` (new); lines that only
/// changed places give none.
fn line_changes(a: &[String], b: &[String]) -> Vec<(bool, String)> {
    let mut count: HashMap<&String, i64> = HashMap::new();
    for l in b {
        *count.entry(l).or_default() += 1;
    }
    let mut out = vec![];
    for l in a {
        let n = count.entry(l).or_default();
        *n -= 1;
        if *n < 0 {
            out.push((false, l.clone()));
        }
    }
    for l in b {
        let n = count.entry(l).or_default();
        if *n > 0 {
            *n -= 1;
            out.push((true, l.clone()));
        }
    }
    out
}

/// How many names or lines of one kind are written out.
const LISTED: usize = 6;

fn names(all: &[&str]) -> String {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for n in all.iter().filter(|n| !n.is_empty()) {
        *count.entry(n).or_default() += 1;
    }
    let mut out: Vec<String> = count
        .iter()
        .take(LISTED)
        .map(|(n, c)| match c {
            1 => n.to_string(),
            c => format!("{n} ({c}×)"),
        })
        .collect();
    if count.len() > LISTED {
        out.push(format!("a ďalšie ({})", count.len() - LISTED));
    }
    out.join(", ")
}

/// The differences as a text to read (Markdown).
pub fn report(d: &Differences) -> String {
    if d.is_empty() {
        return "Bez zmeny: výkresy, výkazy, IFC aj výpočty sú rovnaké.\n".into();
    }
    let mut out = String::new();
    for (sheet, title) in [(false, "Pohľady"), (true, "Výkresy")] {
        let of: Vec<_> = d.drawings.iter().filter(|c| c.sheet == sheet).collect();
        if of.is_empty() {
            continue;
        }
        out += &format!("## {title}, ktoré sa zmenili: {}\n\n", of.len());
        for c in of {
            out += &format!("- **{}**", c.name);
            if let Some(w) = c.whole {
                out += &format!(": {}\n", w.label());
                continue;
            }
            if c.order_only {
                out += ": iné poradie kreslenia (čo čo prekrýva)\n";
                continue;
            }
            if c.elements.is_empty() {
                out += ": iný názov\n";
                continue;
            }
            out += "\n";
            let mut groups: BTreeMap<(Change, &str), Vec<&str>> = BTreeMap::new();
            for (how, category, name) in &c.elements {
                groups.entry((*how, category)).or_default().push(name);
            }
            for ((how, category), list) in groups {
                let what = match category {
                    "" => "Bez kategórie".to_string(),
                    c => creabim_core::words::tr(c),
                };
                let n = names(&list);
                let tail = if n.is_empty() {
                    String::new()
                } else {
                    format!(": {n}")
                };
                out += &format!("  - {what}, {} ({} ks){tail}\n", how.label(), list.len());
            }
        }
        out += "\n";
    }
    if !d.tables.is_empty() {
        out += &format!(
            "## Výkazy, správy a výpočty, ktoré sa zmenili: {}\n\n",
            d.tables.len()
        );
        for (title, lines) in &d.tables {
            out += &format!("- **{title}**");
            if lines.is_empty() {
                out += ": iné poradie riadkov\n";
                continue;
            }
            out += "\n";
            for (new, l) in lines.iter().take(2 * LISTED) {
                out += &format!("  - {}: `{l}`\n", if *new { "nové" } else { "predtým" });
            }
            if lines.len() > 2 * LISTED {
                out += &format!("  - a ďalšie riadky ({})\n", lines.len() - 2 * LISTED);
            }
        }
        out += "\n";
    }
    if !d.ifc.is_empty() {
        out += &format!("## IFC, zmenené prvky: {}\n\n", d.ifc.len());
        for how in [Change::Appeared, Change::Vanished, Change::Look] {
            let list: Vec<&str> = d
                .ifc
                .iter()
                .filter(|(h, _)| *h == how)
                .map(|(_, n)| n.as_str())
                .collect();
            if !list.is_empty() {
                let label = match how {
                    Change::Look => "iný obsah",
                    h => h.label(),
                };
                out += &format!("- {label} ({} ks): {}\n", list.len(), names(&list));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(m: &Model) -> Record {
        let stored = m.iter().map(|e| e.id).collect();
        Record {
            format: FORMAT,
            drawings: drawings(&Keys::new(m, &stored)),
            ..Default::default()
        }
    }

    #[test]
    fn the_same_project_has_no_differences() {
        let m = creabim_core::sample::layered_house();
        let (a, b) = (record(&m), record(&m));
        assert!(!a.drawings.is_empty());
        let d = compare(&a, &b).unwrap();
        assert!(d.is_empty(), "{}", report(&d));
        // and notes read back from their file are the same notes
        let back: Record = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        assert_eq!(a, back);
    }

    #[test]
    fn a_category_switched_off_names_its_view_and_elements() {
        use creabim_core::{Document, Element, Transaction, View};
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut view = Element::new("Pôdorys skúška", ElementKind::View(View::plan(level)));
        doc.commit(Transaction::new("t").insert(view.clone()))
            .unwrap();
        let before = view.clone();
        let a = record(doc.model());
        if let ElementKind::View(v) = &mut view.kind {
            v.hidden.set_category(Category::Windows, true);
        }
        doc.commit(Transaction::new("t").replace(before, view))
            .unwrap();
        let m = doc.model();
        let d = compare(&a, &record(m)).unwrap();
        assert_eq!(d.drawings.len(), 1, "{}", report(&d));
        assert_eq!(d.drawings[0].name, "Pôdorys skúška");
        assert!(d.drawings[0]
            .elements
            .iter()
            .any(|(how, c, _)| *how == Change::Vanished && c == "Windows"));
    }

    #[test]
    fn ifc_lines_renumbered_are_no_change_a_new_size_is() {
        let g = ElementId::from_u128(7).ifc_guid();
        let a = format!("#1=IFCCARTESIANPOINT((0.,1.));\n#2=IFCWALL('{g}',$,'S #1',#1);");
        let b = format!("#8=IFCCARTESIANPOINT((0.,1.));\n#5=IFCWALL('{g}',$,'S #1',#8);");
        let c = b.replace("1.)", "2.)");
        let own = BTreeSet::from([g.clone()]);
        let (a, b, c) = (
            ifc_entities(&a, &own),
            ifc_entities(&b, &own),
            ifc_entities(&c, &own),
        );
        assert_eq!(a.len(), 1);
        assert_eq!(a[&g].name, "IFCWALL S #1");
        assert_eq!(a, b);
        assert_ne!(a, c);
        // a GlobalId made for each file anew
        let pset = |n: u128| {
            let g = ElementId::from_u128(n).ifc_guid();
            let t = format!("#1=IFCPROPERTYSET('{g}',$,'V\\X2\\00FD\\X0\\');");
            ifc_entities(&t, &own)
        };
        assert_eq!(pset(1), pset(2));
        assert_eq!(pset(1).values().next().unwrap().name, "IFCPROPERTYSET Vý");
    }

    #[test]
    fn a_tables_lines_that_differ_are_told() {
        let l = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let d = line_changes(&l(&["a", "b", "b"]), &l(&["b", "c"]));
        assert_eq!(
            d,
            vec![(false, "a".into()), (false, "b".into()), (true, "c".into())]
        );
    }
}
