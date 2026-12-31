//! The drawings of a building as the documentation of a construction is
//! set out by the decree 60/2025 Z. z. (to the Building Act 25/2025
//! Z. z.): C the site drawings, D the building `S01` by profession (ASR
//! the architecture, ZTI plumbing, VYK heating), each drawing numbered
//! and named as the decree's annex 24 names its files
//! (`S01_ASR_001_N01`: the building, the profession, the drawing's number
//! and its kind: N01 the plan of the first storey above ground, P01 of
//! the first below, VYZ foundations, VYS the roof, REZ sections, POH
//! elevations, VVZ lists). One call makes the views still missing (a
//! plan of every storey, two sections, four elevations, the site and
//! roof plans, the lists of windows and doors, the services plans and
//! their legend) and a sheet for every drawing, sized to it.

use crate::section::view_drawing;
use creabim_core::viewmodes::DisplayMode;
use creabim_core::words::tr;
use creabim_core::{
    fixture, levels, Element, ElementId, ElementKind, Model, OpeningKind, ScheduleCategory, Sheet,
    Transaction, View, ViewKind,
};
use glam::DVec2;

/// What [`drawing_set`] made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Made {
    pub views: usize,
    pub sheets: usize,
}

/// The part of the documentation a sheet numbered `number` belongs to,
/// to list it under: `C00`, or the profession of `S01_ASR_...`.
pub fn part_of(number: &str) -> Option<&'static str> {
    part_order(number).map(|p| p.1)
}

/// The same with the part's place in the documentation, from 0.
pub fn part_order(number: &str) -> Option<(usize, &'static str)> {
    PARTS
        .iter()
        .position(|(k, _)| crate::coverpage::number_in(number, k))
        .map(|i| (i, PARTS[i].1))
}

/// A new sheet's number in the part called `part` (its title, as
/// [`part_of`] gives it): after the last of its sheets (`S01_ZTI_003_N01`
/// gives `S01_ZTI_004`), or the part's first (`S01_ZTI_001`); none for
/// a title that is no part's.
pub fn next_in_part(model: &Model, part: &str) -> Option<String> {
    let key = PARTS.iter().find(|(_, t)| *t == part)?.0;
    let mut numbers: Vec<String> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Sheet(s)
                if part_of(&s.number) == Some(part) && crate::coverpage::cover_of(s).is_none() =>
            {
                Some(s.number.clone())
            }
            _ => None,
        })
        .collect();
    numbers.sort();
    let taken = |n: &str| {
        model
            .iter()
            .any(|e| matches!(&e.kind, ElementKind::Sheet(s) if s.number == n))
    };
    // the last number's three digits, one on
    let after = |last: &str| -> Option<String> {
        let b = last.as_bytes();
        let at = (0..b.len().saturating_sub(3))
            .rev()
            .find(|&i| b[i] == b'_' && b[i + 1..i + 4].iter().all(u8::is_ascii_digit))?;
        let n: usize = last[at + 1..at + 4].parse().ok()?;
        let head = &last[..at];
        (n + 1..n + 1000)
            .map(|k| format!("{head}_{k:03}"))
            .find(|x| !taken(x))
    };
    if let Some(n) = numbers.last().and_then(|l| after(l)) {
        return Some(n);
    }
    // the part's first: the building's code (S01) before a trade's
    let first = if key.starts_with('_') {
        let building = model
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Sheet(s) if s.number.starts_with('S') && s.number.contains('_') => {
                    s.number.split('_').next().map(str::to_string)
                }
                _ => None,
            })
            .unwrap_or_else(|| "S01".into());
        format!("{building}{key}001")
    } else {
        format!("{key}001")
    };
    if taken(&first) {
        after(&first)
    } else {
        Some(first)
    }
}

/// The parts of the documentation, by what their sheets' numbers hold:
/// A, B, C, the professions of part D (those the app draws, then every
/// other of annex 24 of the decree 60/2025, "D.x <name> (<code>)") and
/// E. The D numbers of these titles are only names (keys of actions and
/// words): a project shows its own, one after another ([`shown_part`]).
static PARTS: std::sync::LazyLock<Vec<(&'static str, &'static str)>> =
    std::sync::LazyLock::new(|| {
        let mut v: Vec<(&'static str, &'static str)> = vec![
            ("A00_", "A List of documentation"),
            ("B00_", "B Summary report"),
            ("C00_", "C Site drawings"),
            // in the construction portal's order
            ("_ASR_", "D.1 Architecture (ASR)"),
            ("_STA_", "D.2 Structure (STA)"),
            ("_ZTI_", "D.3 Plumbing (ZTI)"),
            ("_VYK_", "D.4 Heating (VYK)"),
            ("_PLY_", "D.7 Gas (PLY)"),
            ("_VZT_", "D.6 Ventilation (VZT)"),
            ("_ELI_", "D.5 Electrical (ELI)"),
            // MED by annex 24; sheets numbered "_MPL_" before are in it too
            ("_MED_", "D.8 Medical gases (MED)"),
        ];
        for (code, _, name) in creabim_core::project::ANNEX24_PROFESSIONS {
            let key: &'static str = Box::leak(format!("_{code}_").into_boxed_str());
            if !v.iter().any(|p| p.0 == key) {
                v.push((
                    key,
                    Box::leak(format!("D.9 {name} ({code})").into_boxed_str()),
                ));
            }
        }
        v.push(("E00_", "E Annexes"));
        v
    });

/// The part titled `title` ([`part_of`]) as `model` numbers it, its
/// "D.x" put right (the parts D one after another, in the portal's order,
/// George 2026-12-05), in the words of `shown` (the title translated);
/// `present` are the parts listed beside it, else those with drawings.
pub fn shown_part(
    model: &Model,
    title: &str,
    shown: &str,
    present: Option<&[&'static str]>,
) -> String {
    let Some(key) = PARTS.iter().find(|p| p.1 == title).map(|p| p.0) else {
        return shown.to_string();
    };
    if !title.starts_with("D.") {
        return shown.to_string();
    }
    let parts = match present {
        Some(p) => p.to_vec(),
        None => crate::coverpage::parts_of(model),
    };
    let mark = crate::coverpage::marks(&parts)
        .into_iter()
        .find(|m| m.0 == key)
        .map(|m| m.1)
        .unwrap_or_else(|| "D".into());
    match shown.split_once(' ') {
        Some((first, rest)) if first.starts_with("D.") => format!("{mark} {rest}"),
        _ => shown.to_string(),
    }
}

/// The key of the part titled `title`: "_ZTI_".
pub fn part_key(title: &str) -> Option<&'static str> {
    PARTS.iter().find(|p| p.1 == title).map(|p| p.0)
}

/// The code of the part a sheet numbered `number` is in: "C", "ASR",
/// "VYK"…
pub fn part_code(number: &str) -> Option<&'static str> {
    let (i, _) = part_order(number)?;
    Some(PARTS[i].0.trim_matches('_').trim_end_matches("00"))
}

/// Can `view` go on a sheet of `part` (None: a sheet outside the parts)?
/// Its own part's views only (George 2026-11-30); a view of no part (a
/// legend or a drawing of every trade) on the trades' sheets. The list of
/// KARI mesh is the structure's, yet it goes beside the foundations'
/// legend on ASR's foundations drawing too (George 2026-12-04).
pub fn fits_part(model: &Model, view: ElementId, part: Option<&str>) -> bool {
    let Some(p) = part else { return true };
    match view_part(model, view) {
        Some(v) if v == p => true,
        Some("STA") if p == "ASR" => matches!(
            model.get(view).map(|e| &e.kind),
            Some(ElementKind::View(View {
                kind: ViewKind::Schedule {
                    category: ScheduleCategory::KariList,
                    ..
                },
                ..
            }))
        ),
        Some(_) => false,
        None => !matches!(p, "A" | "B" | "C" | "E" | "ASR" | "STA"),
    }
}

/// The part of the documentation a view belongs to (George 2026-11-30:
/// placing views on a sheet of ASR lists only ASR's): the part of a sheet
/// it is on already, else its trade's, its list's, and the architecture's
/// for the rest; none for a coordination drawing of every trade.
pub fn view_part(model: &Model, view: ElementId) -> Option<&'static str> {
    use creabim_core::viewmodes::{DisplayMode, Trade};
    use ScheduleCategory as S;
    let on_sheet = model.iter().find_map(|e| match &e.kind {
        ElementKind::Viewport(vp) if vp.view == view => {
            match model.get(vp.sheet).map(|s| &s.kind) {
                Some(ElementKind::Sheet(s)) => part_code(&s.number),
                _ => None,
            }
        }
        _ => None,
    });
    if on_sheet.is_some() {
        return on_sheet;
    }
    let e = model.get(view)?;
    let ElementKind::View(v) = &e.kind else {
        return None;
    };
    // another profession's plan on the architecture (annex 24: BLZ,
    // EPS, KRA…), told by the code ending its name ("1. NP BLZ",
    // "Situácia KRA"), made by [`profession_set`]
    if !v.structural && v.trade.is_none() && DisplayMode::of(v) != DisplayMode::Services {
        if let Some(code) = other_profession(&e.name) {
            return Some(code);
        }
    }
    // the plumbing's own site plan and its legend (George 2026-12-30)
    if crate::ztisite::is_plan(v) || crate::ztisite::is_legend(v) {
        return Some("ZTI");
    }
    // the site plan and its legend: the site drawings; the structural
    // drawings: the structure
    if v.graphics.range.is_site() || v.site_legend {
        return Some("C");
    }
    if v.structural {
        return Some("STA");
    }
    // the fire safety design's plans and legend: the annexes (E00_PBS)
    if v.fire_zones {
        return Some("E");
    }
    if let Some(t) = v.trade {
        return Some(match t {
            Trade::Plumbing => "ZTI",
            Trade::Heating => "VYK",
            Trade::Ventilation => "VZT",
            Trade::MedGas => "MED",
            Trade::Electrical => "ELI",
        });
    }
    if let ViewKind::Schedule { category, .. } = &v.kind {
        return match category {
            S::Structure
            | S::LintelList
            | S::LintelPositions
            | S::RingBeamList
            | S::TimberList
            | S::SteelList
            | S::KariList
            | S::LoadList
            | S::TrussReactions
            | S::RebarDetail
            | S::RebarList => Some("STA"),
            S::DrainSections
            | S::WaterAxonometry
            | S::GasList
            | S::CesspitDetail
            | S::ShaftDetail
            | S::PipeBedding
            | S::ConnectionProfile
            | S::ChamberDetail
            | S::WellDetail => Some("ZTI"),
            S::HeaterList | S::FloorBuildUps | S::HeatingScheme => Some("VYK"),
            S::VentilationHrv => Some("VZT"),
            S::ElectricalList | S::BoardDiagram => Some("ELI"),
            S::Identification => Some("C"),
            S::Documents => Some("A"),
            S::ServicesLegend | S::PipeList => None,
            _ => Some("ASR"),
        };
    }
    match DisplayMode::of(v) {
        DisplayMode::Services => None,
        _ => Some("ASR"),
    }
}

/// The annex 24 profession a view named `name` is drawn for, by the code
/// ending its name ("1. NP BLZ" → "BLZ"): one of those the app has no
/// drawing of its own for (not ASR, STA nor a trade's).
pub fn other_profession(name: &str) -> Option<&'static str> {
    let (code, _) = creabim_core::project::annex24(name.trim().rsplit(' ').next()?)?;
    (!matches!(code, "ASR" | "STA" | "ZTI" | "VYK" | "VZT" | "ELI" | "MED")).then_some(code)
}

/// Is the annex 24 profession `code` one of the site's: the "areálové"
/// table, and the landscape and traffic of the basic one. Its drawing is
/// the site plan, not a plan a storey.
pub fn profession_on_site(code: &str) -> bool {
    creabim_core::project::ANNEX24_PROFESSIONS
        .iter()
        .any(|p| p.0 == code && p.1 == 1)
        || matches!(code, "KRA" | "DOP" | "POD" | "TDZ" | "DDZ")
}

/// Is a drawing of the annex 24 profession `code` in `model` already: a
/// sheet of its part, or a view drawn for it.
pub fn has_profession(model: &Model, code: &str) -> bool {
    let key = format!("_{code}_");
    model.iter().any(|e| match &e.kind {
        ElementKind::Sheet(s) => crate::coverpage::number_in(&s.number, &key),
        ElementKind::View(_) => view_part(model, e.id) == Some(code) && code != "ASR",
        _ => false,
    })
}

/// The drawings of the profession `code` of annex 24 of the decree
/// 60/2025 Z. z., added to `model` (George 2026-12-09: "neviem vytvárať
/// ďalšie profesie, ako to je podľa stavebného zákona"): a plan of each
/// storey drawn for it, made from the architect's plan of that storey,
/// named "1. NP BLZ", each on a sheet of its part numbered as the drawing
/// set numbers a trade's (`S01_BLZ_001_N01`, P01 below ground); the
/// trades' (ZTI, PLY, VYK, VZT, ELI, MED) with their legend beside. A
/// profession of the site (the "areálové" table, landscape and traffic)
/// gets the site plan instead (`S01_KRA_001_SIT`). Statics: the
/// structural plan; the trades: their own pipes and devices; any other:
/// the building as a blind underlay to draw on. Gas is drawn in the
/// plumbing's plan (the app keeps them one trade). Views and sheets there
/// already are kept, so it adds only what is missing; none when nothing
/// is (or ASR, which the drawing set makes).
pub fn profession_set(model: &Model, code: &str) -> Option<(Transaction, Made)> {
    use creabim_core::viewmodes::{Purpose, Trade};
    let (code, _) = creabim_core::project::annex24(code)?;
    if code == "ASR" {
        return None;
    }
    let mut b = Builder {
        m: model.clone(),
        tx: Transaction::new("Add profession"),
        made: Made::default(),
        fixed: false,
    };
    let part = format!("S01_{code}");
    let on_sheet = |m: &Model, view: ElementId| {
        m.iter()
            .any(|e| matches!(&e.kind, ElementKind::Viewport(vp) if vp.view == view))
    };
    if profession_on_site(code) {
        let site = b.find(|_, v| {
            matches!(v.kind, ViewKind::Plan { .. })
                && v.graphics.range.is_site()
                && other_profession_view(v)
        })?;
        let Some(ElementKind::View(from)) = b.m.get(site).map(|e| e.kind.clone()) else {
            return None;
        };
        let title = format!("{} {code}", tr("Site plan"));
        let v = b.find(|e, _| e.name == title).unwrap_or_else(|| {
            let mut v = from;
            v.browser_order = None;
            v.site_legend = false;
            b.view(title.clone(), v)
        });
        if !on_sheet(&b.m, v) {
            b.sheet(format!("{part}_001_SIT"), tr("Site plan"), &[v]);
        }
        return (b.made.views + b.made.sheets > 0).then_some((b.tx, b.made));
    }
    let purpose = match code {
        "STA" => Purpose::Structural,
        "ZTI" | "PLY" => Purpose::Trade(Trade::Plumbing),
        "VYK" => Purpose::Trade(Trade::Heating),
        "VZT" => Purpose::Trade(Trade::Ventilation),
        "ELI" => Purpose::Trade(Trade::Electrical),
        "MED" => Purpose::Trade(Trade::MedGas),
        _ => Purpose::Blind,
    };
    // the storeys as the drawing set has them: with walls of their own,
    // from the lowest up, N01… above ground and P01… below
    let storeys: Vec<(ElementId, String, f64)> = levels::sorted(model)
        .into_iter()
        .filter(|(id, ..)| {
            model
                .iter()
                .any(|e| matches!(&e.kind, ElementKind::Wall(w) if w.level == *id))
        })
        .map(|(id, name, l)| (id, name, l.elevation))
        .collect();
    if storeys.is_empty() {
        return None;
    }
    // the footings' level under the lowest storey is no storey: the
    // statics draws its foundations there (VYZ), the others nothing
    let footings = model
        .iter()
        .find_map(|e| match &e.kind {
            ElementKind::Footing(f) => Some(f.plan_level(model)),
            _ => None,
        })
        .filter(|l| storeys.len() > 1 && storeys.first().map(|s| s.0) == Some(*l));
    // the trade's legend, as the drawing set makes it
    let legend = match purpose {
        Purpose::Trade(t) => Some(
            b.find(|_, v| {
                matches!(v.kind, ViewKind::Schedule { category, .. }
                    if category == ScheduleCategory::ServicesLegend)
                    && !v.site_legend
                    && !v.fire_zones
                    && v.trade == Some(t)
            })
            .unwrap_or_else(|| {
                let mut v = View::schedule(ScheduleCategory::ServicesLegend);
                v.trade = Some(t);
                b.view(format!("{} {code}", tr("Legend")), v)
            }),
        ),
        _ => None,
    };
    let (mut above, mut below) = (
        0,
        storeys
            .iter()
            .filter(|s| s.2 < -1.0 && Some(s.0) != footings)
            .count()
            + 1,
    );
    let mut n = 0;
    for (level, name, z) in &storeys {
        let foundations = Some(*level) == footings;
        if foundations && purpose != Purpose::Structural {
            continue;
        }
        let storey = if foundations {
            "VYZ".to_string()
        } else if *z < -1.0 {
            below -= 1;
            format!("P{below:02}")
        } else {
            above += 1;
            format!("N{above:02}")
        };
        n += 1;
        let on = |v: &View| matches!(v.kind, ViewKind::Plan { level: l, .. } if l == *level);
        let title = format!("{name} {code}");
        // its plan there already: by its name, else the statics' one of
        // the storey by whatever name (George's "1. NP STA")
        let found = b.find(|e, v| on(v) && e.name == title).or_else(|| {
            (purpose == Purpose::Structural)
                .then(|| b.find(|_, v| on(v) && v.structural && v.graphics.range.is_storey()))
                .flatten()
        });
        let v = match found {
            Some(v) => v,
            None => {
                // the architect's plan of the storey, else a new one
                let arch = b.find(|_, v| {
                    on(v)
                        && !v.ceiling_plan
                        && v.graphics.range.is_storey()
                        && DisplayMode::of(v) == DisplayMode::Architecture
                        && other_profession_view(v)
                });
                let mut v = match arch.and_then(|a| b.m.get(a)).map(|e| &e.kind) {
                    Some(ElementKind::View(v)) => v.clone(),
                    _ => levels::plan_of(&b.m, *level, *z),
                };
                v.browser_order = None;
                v.masonry = false;
                purpose.apply(&mut v);
                if purpose == Purpose::Blind {
                    // the profession writes its own dimensions and notes
                    // on it (the architect's are the architect's view's,
                    // never on this one); the trades' tags stay off
                    for c in [
                        creabim_core::visibility::Category::Dimensions,
                        creabim_core::visibility::Category::Notes,
                    ] {
                        v.hidden.set_category(c, false);
                    }
                }
                if matches!(purpose, Purpose::Trade(_)) {
                    // the trades' plans at 1:50, as the drawing set
                    v.scale = 50.0;
                }
                b.view(title, v)
            }
        };
        if on_sheet(&b.m, v) {
            continue;
        }
        let views: Vec<ElementId> = std::iter::once(v).chain(legend).collect();
        b.sheet(
            format!("{part}_{n:03}_{storey}"),
            if foundations {
                tr("Foundations")
            } else {
                format!("{} {name}", tr("Floor plan"))
            },
            &views,
        );
    }
    (b.made.views + b.made.sheets > 0).then_some((b.tx, b.made))
}

/// A view that is the architect's own, not one made for a profession
/// (structure, a trade, fire safety or one of annex 24's others).
fn other_profession_view(v: &View) -> bool {
    !v.structural && v.trade.is_none() && !v.fire_zones && !v.coordination
}

/// The file a sheet of the set numbered `number` is exported to, as annex
/// 24 names it: `prefix` (the construction's ID, the stage, the building
/// in its group and its code) before the sheet's number. None for a
/// sheet outside the set, or with no prefix given. The documentation's
/// `revision` ends the name.
pub fn file_name(prefix: &str, number: &str, revision: &str) -> Option<String> {
    let prefix = prefix.trim().trim_matches('_');
    (!prefix.is_empty() && part_of(number).is_some())
        .then(|| format!("{prefix}_{number}_{revision}"))
}

struct Builder {
    /// The model with what has been made so far.
    m: Model,
    tx: Transaction,
    made: Made,
    /// A view it found was put right.
    fixed: bool,
}

impl Builder {
    fn add(&mut self, e: Element) -> ElementId {
        let id = e.id;
        let one = Transaction::new("one").insert(e.clone());
        if one.apply(&mut self.m).is_ok() {
            let tx = std::mem::replace(&mut self.tx, Transaction::new(""));
            self.tx = tx.insert(e);
        }
        id
    }

    /// Change the element `id` as `f` does, in the model and the
    /// transaction.
    fn edit(&mut self, id: ElementId, f: impl Fn(&mut Element)) {
        let Some(old) = self.m.get(id).cloned() else {
            return;
        };
        let mut now = old.clone();
        f(&mut now);
        if now == old {
            return;
        }
        let one = Transaction::new("one").replace(old.clone(), now.clone());
        if one.apply(&mut self.m).is_ok() {
            let tx = std::mem::replace(&mut self.tx, Transaction::new(""));
            self.tx = tx.replace(old, now);
            self.fixed = true;
        }
    }

    fn view(&mut self, name: String, v: View) -> ElementId {
        self.made.views += 1;
        self.add(Element::new(name, ElementKind::View(v)))
    }

    fn find(&self, pick: impl Fn(&Element, &View) -> bool) -> Option<ElementId> {
        self.m.iter().find_map(|e| match &e.kind {
            ElementKind::View(v) if v.callout.is_none() && pick(e, v) => Some(e.id),
            _ => None,
        })
    }

    /// A view's size on paper, mm.
    fn size(&self, view: ElementId) -> DVec2 {
        let scale = match self.m.get(view).map(|e| &e.kind) {
            Some(ElementKind::View(v)) => v.paper_scale(),
            _ => 100.0,
        };
        view_drawing(&self.m, view)
            .and_then(|d| d.bounds())
            .map_or(DVec2::new(100.0, 100.0), |(lo, hi)| {
                (hi - lo) * 1000.0 / scale
            })
    }

    /// A sheet `number` called `name` with the list of windows or doors
    /// `view` on it, unless there is one with that number: an A4 standing
    /// up, the list in its top left corner over the title block (ASR_008,
    /// George 2026-11-23).
    fn list_sheet(&mut self, number: String, name: String, view: ElementId) {
        if self
            .m
            .iter()
            .any(|e| matches!(&e.kind, ElementKind::Sheet(s) if s.number == number))
        {
            return;
        }
        let sheet = self.add(Element::new(
            name,
            ElementKind::Sheet(crate::joinerylist::portrait_a4(number)),
        ));
        self.made.sheets += 1;
        let at = crate::sheet::top_left_spot(&self.m, sheet, view);
        let vp = crate::sheet::new_viewport(&self.m, sheet, view, at);
        self.add(Element::new("Viewport", ElementKind::Viewport(vp)));
    }

    /// A sheet `number` called `name` with `views` on it, unless there
    /// is one with that number: the smallest A size they fit on beside
    /// one another (two to a row), over the title block.
    fn sheet(&mut self, number: String, name: String, views: &[ElementId]) {
        if views.is_empty()
            || self
                .m
                .iter()
                .any(|e| matches!(&e.kind, ElementKind::Sheet(s) if s.number == number))
        {
            return;
        }
        let sizes: Vec<DVec2> = views.iter().map(|v| self.size(*v)).collect();
        // two drawings to a row
        let (mut w, mut h) = (0.0, 0.0);
        for row in sizes.chunks(2) {
            w = row.iter().map(|s| s.x + 20.0).sum::<f64>().max(w);
            h += row.iter().map(|s| s.y).fold(0.0, f64::max) + 25.0;
        }
        // a drawing with its legends: the legends in a column beside it
        let legend = |v: &ElementId| {
            matches!(self.m.get(*v).map(|e| &e.kind),
                Some(ElementKind::View(x)) if matches!(x.kind, ViewKind::Schedule { .. }))
        };
        if views.len() > 2 && !legend(&views[0]) && views[1..].iter().all(legend) {
            let side = &sizes[1..];
            w = sizes[0].x + 20.0 + side.iter().map(|s| s.x + 20.0).fold(0.0, f64::max);
            h = (sizes[0].y + 25.0).max(side.iter().map(|s| s.y + 25.0).sum());
        }
        let (need_w, need_h) = (w + 40.0, h + 75.0);
        let size = Sheet::SIZES
            .iter()
            .filter(|(_, sw, sh)| *sw >= need_w && *sh >= need_h)
            .min_by(|a, b| (a.1 * a.2).total_cmp(&(b.1 * b.2)))
            .map_or("A0", |s| s.0);
        let sheet = self.add(Element::new(
            name,
            ElementKind::Sheet(Sheet::a(number, size)),
        ));
        self.made.sheets += 1;
        for v in views {
            let at = crate::sheet::free_spot(&self.m, sheet, *v);
            let vp = crate::sheet::new_viewport(&self.m, sheet, *v, at);
            self.add(Element::new("Viewport", ElementKind::Viewport(vp)));
        }
    }
}

/// The plant room's connection scheme on its sheet (George 2026-12-04):
/// the scheme's view and a sheet of the heating's part numbered
/// `S01_VYK_00n_SCH` with it, made when the model has none; and the sheet
/// it stands on (none when the model has no heat source or cylinder).
pub fn heating_scheme_sheet(model: &Model) -> Option<(Option<Transaction>, ElementId)> {
    if crate::heatscheme::scheme(model).is_empty() {
        return None;
    }
    let view = model.iter().find_map(|e| match &e.kind {
        ElementKind::View(v)
            if matches!(v.kind, ViewKind::Schedule { category, .. }
                if category == ScheduleCategory::HeatingScheme) =>
        {
            Some(e.id)
        }
        _ => None,
    });
    // already on a sheet: that one, on the paper the scheme fits now
    // (George 2026-12-05: a 3×A4, not the 9×A4 it was first put on)
    if let Some(v) = view {
        let on = model.iter().find_map(|e| match &e.kind {
            ElementKind::Viewport(vp) if vp.view == v => Some((e.id, vp.sheet)),
            _ => None,
        });
        if let Some((vp_id, sheet)) = on {
            return Some((refit_scheme_sheet(model, sheet, vp_id, v), sheet));
        }
    }
    let mut b = Builder {
        m: model.clone(),
        tx: Transaction::new("Plant room connection scheme"),
        made: Made::default(),
        fixed: false,
    };
    let v = view.unwrap_or_else(|| {
        b.view(
            tr("Plant room connection scheme"),
            View::schedule(ScheduleCategory::HeatingScheme),
        )
    });
    let building = model
        .iter()
        .find_map(|e| match &e.kind {
            ElementKind::Sheet(s) if s.number.starts_with('S') && s.number.contains('_') => {
                s.number.split('_').next().map(str::to_string)
            }
            _ => None,
        })
        .unwrap_or_else(|| "S01".into());
    let part = format!("{building}_VYK");
    let taken = |k: usize| {
        let key = format!("{part}_{k:03}_");
        model
            .iter()
            .any(|e| matches!(&e.kind, ElementKind::Sheet(s) if s.number.starts_with(&key)))
    };
    let k = (1..1000).find(|k| !taken(*k)).unwrap_or(999);
    let number = format!("{part}_{k:03}_SCH");
    let (size, at) = scheme_paper(&b.m, v, &Sheet::a(number.clone(), "A3"))?;
    let sheet = b.add(Element::new(
        tr("Plant room connection scheme"),
        ElementKind::Sheet(Sheet::a(number, size)),
    ));
    b.made.sheets += 1;
    let vp = crate::sheet::new_viewport(&b.m, sheet, v, at);
    b.add(Element::new("Viewport", ElementKind::Viewport(vp)));
    Some((Some(b.tx), sheet))
}

/// Cesspit `id` drawn and dimensioned on a sheet of the plumbing's part
/// numbered `S01_ZTI_00n_ZUM` (George 2026-12-11), made when it has none;
/// and the sheet it stands on. The drawing's scale follows its size.
/// None when `id` is no cesspit.
pub fn cesspit_sheet(model: &Model, id: ElementId) -> Option<(Option<Transaction>, ElementId)> {
    use crate::cesspitdetail as cd;
    detail_sheet(
        model,
        id,
        Detail {
            label: "Cesspit drawing",
            suffix: "ZUM",
            views_of: cd::views_of,
            new_view: cd::new_view,
            keep_scale: cd::keep_scale,
        },
    )
}

/// Water meter shaft `id` drawn and dimensioned on a sheet of the
/// plumbing's part numbered `S01_ZTI_00n_VS` as the office's ZTI.006_VS
/// (George 2026-12-14), made when it has none; and the sheet it stands
/// on. None when `id` is no water meter shaft.
pub fn shaft_sheet(model: &Model, id: ElementId) -> Option<(Option<Transaction>, ElementId)> {
    use crate::shaftdetail as sd;
    detail_sheet(
        model,
        id,
        Detail {
            label: "Shaft drawing",
            suffix: "VS",
            views_of: sd::views_of,
            new_view: sd::new_view,
            keep_scale: sd::keep_scale,
        },
    )
}

/// The sheet of inspection chamber `id`'s drawing (Wavin Tegra 425), as
/// [`cesspit_sheet`].
pub fn chamber_sheet(model: &Model, id: ElementId) -> Option<(Option<Transaction>, ElementId)> {
    use crate::tegradetail as td;
    detail_sheet(
        model,
        id,
        Detail {
            label: "Inspection chamber drawing",
            suffix: "RS",
            views_of: td::views_of,
            new_view: td::new_view,
            keep_scale: td::keep_scale,
        },
    )
}

/// The sheet of drilled soakaway well `id`'s section, as
/// [`cesspit_sheet`].
pub fn well_sheet(model: &Model, id: ElementId) -> Option<(Option<Transaction>, ElementId)> {
    use crate::welldetail as wd;
    detail_sheet(
        model,
        id,
        Detail {
            label: "Soakaway well drawing",
            suffix: "VST",
            views_of: wd::views_of,
            new_view: wd::new_view,
            keep_scale: wd::keep_scale,
        },
    )
}

/// How a site object's own drawing is found and made (the cesspit's,
/// the water meter shaft's).
struct Detail {
    label: &'static str,
    /// The sheet number's ending: ZUM, VS.
    suffix: &'static str,
    views_of: fn(&Model, ElementId) -> Vec<ElementId>,
    new_view: fn(&Model, ElementId) -> Option<Element>,
    keep_scale: fn(&Model) -> Option<Transaction>,
}

/// Object `id`'s drawing on a sheet of the plumbing's part of its own,
/// made when it has none; and that sheet.
fn detail_sheet(
    model: &Model,
    id: ElementId,
    d: Detail,
) -> Option<(Option<Transaction>, ElementId)> {
    // its scale as its size wants, first
    let mut m = model.clone();
    let mut tx = Transaction::new(d.label);
    if let Some(f) = (d.keep_scale)(&m) {
        if f.apply(&mut m).is_ok() {
            tx.ops.extend(f.ops);
        }
    }
    let paper = |m: &Model, v: ElementId, like: &Sheet| {
        let points = view_drawing(m, v)?
            .items
            .iter()
            .flat_map(|i| i.extent())
            .collect();
        fit_paper(m, v, like, points)
    };
    // drawn already: its sheet, on the paper it fits now
    for v in (d.views_of)(&m, id) {
        let on = m.iter().find_map(|e| match &e.kind {
            ElementKind::Viewport(vp) if vp.view == v => Some((e.id, vp.sheet)),
            _ => None,
        });
        if let Some((vp, sheet)) = on {
            if let Some(f) = refit_sheet(&m, sheet, vp, v, paper) {
                tx.ops.extend(f.ops);
            }
            return Some(((!tx.ops.is_empty()).then_some(tx), sheet));
        }
    }
    let view = match (d.views_of)(&m, id).first() {
        Some(v) => *v,
        None => {
            let view = (d.new_view)(&m, id)?;
            let vid = view.id;
            let one = Transaction::new("view").insert(view.clone());
            one.apply(&mut m).ok()?;
            tx = tx.insert(view);
            vid
        }
    };
    let name = m.get(view)?.name.clone();
    let building = model
        .iter()
        .find_map(|e| match &e.kind {
            ElementKind::Sheet(s) if s.number.starts_with('S') && s.number.contains('_') => {
                s.number.split('_').next().map(str::to_string)
            }
            _ => None,
        })
        .unwrap_or_else(|| "S01".into());
    let part = format!("{building}_ZTI");
    let taken = |k: usize| {
        let key = format!("{part}_{k:03}_");
        model
            .iter()
            .any(|e| matches!(&e.kind, ElementKind::Sheet(s) if s.number.starts_with(&key)))
    };
    let k = (1..1000).find(|k| !taken(*k)).unwrap_or(999);
    let number = format!("{part}_{k:03}_{}", d.suffix);
    let (size, at) = paper(&m, view, &Sheet::a(number.clone(), "A3"))?;
    let sheet = Element::new(name, ElementKind::Sheet(Sheet::a(number, size)));
    let sid = sheet.id;
    let one = Transaction::new("sheet").insert(sheet.clone());
    one.apply(&mut m).ok()?;
    let vp = crate::sheet::new_viewport(&m, sid, view, at);
    Some((
        Some(
            tx.insert(sheet)
                .insert(Element::new("Viewport", ElementKind::Viewport(vp))),
        ),
        sid,
    ))
}

/// The smallest paper the plant room's scheme `view` goes on whole, in
/// the frame's top left corner and clear of the title block (George
/// 2026-12-05: on a 3×A4), like `sheet`; with the spot its middle goes
/// on.
fn scheme_paper(model: &Model, view: ElementId, like: &Sheet) -> Option<(&'static str, DVec2)> {
    let points: Vec<DVec2> = crate::heatscheme::drawing(view, &model.get(view)?.name, model)
        .items
        .iter()
        .flat_map(|i| i.extent())
        .collect();
    fit_paper(model, view, like, points)
}

/// The smallest paper `view`, whose drawing reaches `points`, goes on
/// whole in the frame's top left corner, clear of the title block; with
/// the spot its middle goes on.
fn fit_paper(
    model: &Model,
    view: ElementId,
    like: &Sheet,
    points: Vec<DVec2>,
) -> Option<(&'static str, DVec2)> {
    use crate::sheet::{BINDING, LIST_INSET, MARGIN};
    let scale = match model.get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => v.paper_scale(),
        _ => return None,
    };
    let k = 1000.0 / scale;
    let d = view_drawing(model, view)?;
    let (lo, hi) = d.bounds()?;
    let target = (lo + hi) / 2.0;
    let half = (hi - lo) * k / 2.0;
    let mut sizes: Vec<_> = Sheet::SIZES.to_vec();
    sizes.sort_by(|a, b| (a.1 * a.2).total_cmp(&(b.1 * b.2)));
    let mut last = None;
    for (name, w, h) in sizes {
        let at = DVec2::new(
            BINDING + LIST_INSET + half.x,
            h - MARGIN - LIST_INSET - half.y,
        );
        last = Some((name, at));
        if half.x * 2.0 > w - BINDING - MARGIN - 2.0 * LIST_INSET
            || half.y * 2.0 > h - 2.0 * MARGIN - 2.0 * LIST_INSET
        {
            continue;
        }
        let mut s = like.clone();
        s.width = w;
        s.height = h;
        let (blo, bhi) = crate::sheet::title_block_bounds(model, &s);
        let hit = points.iter().any(|q| {
            let on = at + (*q - target) * k;
            on.x > blo.x - 1.0 && on.x < bhi.x + 1.0 && on.y > blo.y - 1.0 && on.y < bhi.y + 1.0
        });
        if !hit {
            return Some((name, at));
        }
    }
    last
}

/// The change that puts the scheme's sheet `sheet` on the paper the
/// scheme fits now with its viewport `vp` in the top left corner; none
/// when it is so already, or the sheet holds other views too.
fn refit_scheme_sheet(
    model: &Model,
    sheet: ElementId,
    vp: ElementId,
    view: ElementId,
) -> Option<Transaction> {
    refit_sheet(model, sheet, vp, view, scheme_paper)
}

/// [`refit_scheme_sheet`] for any drawing, its paper found by `paper`.
fn refit_sheet(
    model: &Model,
    sheet: ElementId,
    vp: ElementId,
    view: ElementId,
    paper: impl Fn(&Model, ElementId, &Sheet) -> Option<(&'static str, DVec2)>,
) -> Option<Transaction> {
    let others = model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Viewport(x) if x.sheet == sheet && e.id != vp));
    if others {
        return None;
    }
    let (se, ve) = (model.get(sheet)?.clone(), model.get(vp)?.clone());
    let (ElementKind::Sheet(s), ElementKind::Viewport(v)) = (&se.kind, &ve.kind) else {
        return None;
    };
    let (size, at) = paper(model, view, s)?;
    let fresh = Sheet::a(s.number.clone(), size);
    let target = crate::sheet::new_viewport(model, sheet, view, at).target;
    let same_paper = (fresh.width - s.width).abs() < 0.5 && (fresh.height - s.height).abs() < 0.5;
    if same_paper && v.center.distance(at) < 0.5 && v.target.distance(target) < 1e-6 {
        return None;
    }
    let mut s2 = se.clone();
    if let ElementKind::Sheet(x) = &mut s2.kind {
        x.width = fresh.width;
        x.height = fresh.height;
    }
    let mut v2 = ve.clone();
    if let ElementKind::Viewport(x) = &mut v2.kind {
        x.center = at;
        x.target = target;
        x.crop = None;
    }
    let mut tx = Transaction::new("Plant room connection scheme on its paper");
    if !same_paper {
        tx = tx.replace(se, s2);
    }
    Some(tx.replace(ve, v2))
}

/// The views and sheets still missing from the drawing set of `model`;
/// none when it has no walls yet or nothing is missing.
pub fn drawing_set(model: &Model) -> Option<(Transaction, Made)> {
    set(model, false)
}

/// The frame of the drawing set a new project starts with, before
/// anything is drawn: the site, a plan a storey with its legends, the
/// sections and elevations, the lists of windows and doors and the list
/// of documentation.
pub fn skeleton(model: &Model) -> Option<(Transaction, Made)> {
    set(model, true)
}

/// The excavation plan ("Pôdorys výkopov", George 2026-12-04) when the
/// project has none yet: a plan of the footings' storey (else the lowest)
/// that alone draws the building pit, the footings' trenches and the
/// platforms (see [`crate::excavplan`]). It goes on no
/// sheet: George places it on one himself when he needs it printed.
pub fn excavation_view(model: &Model) -> Option<(String, View)> {
    let has = model.iter().any(|e| {
        matches!(&e.kind, ElementKind::View(v)
            if matches!(v.kind, ViewKind::Plan { .. }) && v.graphics.range.excavation)
    });
    if has {
        return None;
    }
    // the lowest level a footing stands on (George's "Základy")
    let footings = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Footing(f) => model.level(f.level).map(|l| (f.level, l.elevation)),
            _ => None,
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let (level, z) = footings.or_else(|| {
        model
            .levels()
            .map(|(e, l)| (e.id, l.elevation))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    })?;
    // drawn as the architect's plan of that level draws it (George's
    // "Základy ASR" stops its range under 1. NP, so the walls of the
    // storey over it are not cut)
    let like = model.iter().find_map(|e| match &e.kind {
        ElementKind::View(x)
            if matches!(x.kind, ViewKind::Plan { level: l, .. } if l == level)
                && x.callout.is_none()
                && x.graphics.range.is_storey()
                && !x.ceiling_plan
                && !x.structural
                && x.trade.is_none()
                && DisplayMode::of(x) == DisplayMode::Architecture =>
        {
            Some(x)
        }
        _ => None,
    });
    let mut v = match like {
        Some(x) => {
            let mut v = View::plan(level);
            v.kind = x.kind.clone();
            v.scale = x.scale;
            v.style = x.style;
            v.graphics = x.graphics.clone();
            v.turn = x.turn;
            v
        }
        None => {
            let mut v = levels::plan_of(model, level, z);
            // up to just under the next level, its walls left out
            let next = model
                .levels()
                .map(|(_, l)| l.elevation - z)
                .filter(|d| *d > 0.3)
                .fold(f64::MAX, f64::min);
            if next < f64::MAX {
                v.graphics.range.top = Some(creabim_core::graphics::RangeLimit {
                    level,
                    offset: next - 0.2,
                });
                if let ViewKind::Plan { cut_height, .. } = &mut v.kind {
                    *cut_height = cut_height.min(next - 0.25);
                }
            }
            v
        }
    };
    v.graphics.range.excavation = true;
    v.hidden
        .set_category(creabim_core::visibility::Category::Pipes, true);
    Some((tr("Excavation plan"), v))
}

/// The notes of George's foundations drawing (ASR.002), as its legend
/// writes them; the project's to change or switch off one by one.
pub const FOUNDATION_NOTES: [&str; 4] = [
    "before the foundation structure is concreted, the penetrations for the individual installations must be left out according to the drawings of the respective trades",
    "make the strip footings of concrete C 16/20; cast the base slab and the infill of the formwork blocks of concrete C 16/20 too",
    "if less bearing soil (under 125 kPa) is found in the footing bottom, contact the structural engineer to widen the strip footings",
    "the underside of the strip footing must lie at least 100 cm deep in the undisturbed (original) ground",
];

/// The foundations' legend of materials (of the footings' storey
/// `level`), made when missing with the notes of George's sample
/// (ASR.002), each switchable (2026-11-27).
fn foundations_legend(b: &mut Builder, level: ElementId, name: &str) -> ElementId {
    b.find(|_, x| {
        matches!(x.kind, ViewKind::Schedule { category, .. }
            if category == ScheduleCategory::MaterialLegend)
            && x.of_level == Some(level)
    })
    .unwrap_or_else(|| {
        let mut x = View::schedule(ScheduleCategory::MaterialLegend);
        x.of_level = Some(level);
        x.notes = FOUNDATION_NOTES
            .iter()
            .map(|t| tr(t))
            .collect::<Vec<_>>()
            .join("\n");
        b.view(format!("{} {name}", tr("Legend of materials")), x)
    })
}

/// The site plan's view: seen from above with the footprint (on any
/// level, whatever its scale), else a small-scale plan of `bottom` seen
/// from above (its "outer walls only" switched off). Another profession's
/// copy of it is not it.
fn site_view(b: &Builder, bottom: ElementId) -> Option<ElementId> {
    let on = |v: &View, l: ElementId| matches!(v.kind, ViewKind::Plan { level, .. } if level == l);
    let site = |e: &Element, v: &View| {
        matches!(v.kind, ViewKind::Plan { .. })
            && v.graphics.range.is_site()
            && other_profession_view(v)
            && other_profession(&e.name).is_none()
    };
    b.find(|e, v| site(e, v) && on(v, bottom))
        .or_else(|| b.find(site))
        .or_else(|| b.find(|_, v| on(v, bottom) && v.graphics.range.from_above && v.scale > 150.0))
}

/// The sheet `view` stands on.
fn sheet_with(m: &Model, view: ElementId) -> Option<ElementId> {
    m.iter().find_map(|e| match &e.kind {
        ElementKind::Viewport(vp) if vp.view == view => Some(vp.sheet),
        _ => None,
    })
}

/// The map put in (its drawings and orthophoto) shown in the site plan
/// `site` too, when it shows none of it: a site plan made after the map
/// was put in (George 2026-12-21: the map made only the "3D terén" plan).
fn show_map(b: &mut Builder, site: ElementId) {
    let Some(group) = b.m.project_info().map(|(_, p)| p.map_group.clone()) else {
        return;
    };
    let map: Vec<Element> = group
        .iter()
        .filter_map(|id| b.m.get(*id))
        .filter(|e| matches!(e.kind, ElementKind::Reference(_)))
        .cloned()
        .collect();
    let has =
        |e: &Element| matches!(&e.kind, ElementKind::Reference(r) if r.shown_in.contains(&site));
    if map.iter().any(has) {
        return;
    }
    for old in map {
        let mut now = old.clone();
        if let ElementKind::Reference(r) = &mut now.kind {
            r.shown_in.push(site);
        }
        let one = Transaction::new("one").replace(old.clone(), now.clone());
        if one.apply(&mut b.m).is_ok() {
            let tx = std::mem::replace(&mut b.tx, Transaction::new(""));
            b.tx = tx.replace(old, now);
            b.fixed = true;
        }
    }
}

/// Lays `view` in a free spot of `sheet`.
fn lay_on(b: &mut Builder, sheet: ElementId, view: ElementId, at: DVec2) {
    let vp = crate::sheet::new_viewport(&b.m, sheet, view, at);
    b.add(Element::new("Viewport", ElementKind::Viewport(vp)));
    b.fixed = true;
}

/// Part C: the site plan seen from above on the lowest storey `bottom`,
/// its legend, the area data and the identification, on `C00_SIT_001`.
/// Returns the site plan's view.
fn site_part(b: &mut Builder, bottom: ElementId) -> ElementId {
    let site = site_view(b, bottom).unwrap_or_else(|| {
        let mut v = View::plan(bottom);
        v.graphics.range.from_above = true;
        v.graphics.range.footprint = true;
        v.scale = 200.0;
        b.view(tr("Site plan"), v)
    });
    show_map(b, site);
    // its legend, always: the map's lines, the building, the networks
    // drawn now or later (George 2026-11-29: a site plan made before its
    // networks never got one)
    let legend = b
        .find(|_, v| v.site_legend && v.trade.is_none())
        .unwrap_or_else(|| {
            let mut v = View::schedule(ScheduleCategory::ServicesLegend);
            v.site_legend = true;
            b.view(tr("Site plan legend"), v)
        });
    // beside it the area data and the identification of the construction
    let schedule = |b: &mut Builder, c: ScheduleCategory, name: &str| {
        b.find(|_, v| matches!(v.kind, ViewKind::Schedule { category, .. } if category == c))
            .unwrap_or_else(|| b.view(tr(name), View::schedule(c)))
    };
    let figures = schedule(b, ScheduleCategory::BuildingFigures, "Area data");
    let ident = schedule(b, ScheduleCategory::Identification, "Identification data");
    const NUMBER: &str = "C00_SIT_001";
    b.sheet(
        NUMBER.into(),
        tr("Site plan"),
        &[site, legend, figures, ident],
    );
    // the sheet was there but the site plan is on none (deleted and made
    // again): back on it
    if sheet_with(&b.m, site).is_none() {
        let sheet = b.m.iter().find_map(|e| match &e.kind {
            ElementKind::Sheet(s) if s.number == NUMBER => Some(e.id),
            _ => None,
        });
        if let Some(sheet) = sheet {
            let at = crate::sheet::free_spot(&b.m, sheet, site);
            lay_on(b, sheet, site, at);
        }
    }
    // a site plan's sheet made before: its legend beside it, once
    if let (None, Some(sheet)) = (sheet_with(&b.m, legend), sheet_with(&b.m, site)) {
        let at = crate::sheet::legend_spot(&b.m, sheet, legend);
        lay_on(b, sheet, legend, at);
    }
    site
}

/// The site plan's sheet, its drawing made first when the project has
/// none: the site plan alone, without the rest of the drawing set, and
/// with no walls drawn yet too (George 2026-12-21: "neviem vytvorit
/// vykres situacia"). The transaction is empty when nothing is missing;
/// none for a project with no level.
pub fn site_plan_sheet(model: &Model) -> Option<(Transaction, ElementId)> {
    let levels = levels::sorted(model);
    let walled = |id: ElementId| {
        model
            .iter()
            .any(|e| matches!(&e.kind, ElementKind::Wall(w) if w.level == id))
    };
    let bottom = levels
        .iter()
        .find(|l| walled(l.0))
        .or_else(|| levels.iter().find(|l| l.2.elevation > -1.0))
        .or_else(|| levels.first())?
        .0;
    let mut b = Builder {
        m: model.clone(),
        tx: Transaction::new("Site plan drawing"),
        made: Made::default(),
        fixed: false,
    };
    if let Some(site) = site_view(&b, bottom) {
        if let Some(sheet) = sheet_with(&b.m, site) {
            show_map(&mut b, site);
            return Some((b.tx, sheet));
        }
    }
    let site = site_part(&mut b, bottom);
    let sheet = sheet_with(&b.m, site)?;
    Some((b.tx, sheet))
}

/// The plumbing's site plan (gas with it), its legend and its sheet
/// `S01_ZTI_00n_SIT` (George 2026-12-30: made from the architect's site
/// plan without its dimensions, as he dimensions other things in it by
/// hand): what is missing is made, and the sheet. The plan shows the
/// ground, the map, the networks and the objects as the architect's
/// does, now and later; what is written and drafted in the architect's
/// is copied, the plumber's own from then on; its dimensions stay its
/// own. The transaction is empty when nothing is missing; none for a
/// project with no level.
pub fn zti_site_sheet(model: &Model) -> Option<(Transaction, ElementId)> {
    let mut b = Builder {
        m: model.clone(),
        tx: Transaction::new("Site plan ZTI"),
        made: Made::default(),
        fixed: false,
    };
    let sheet = zti_site_part(&mut b)?;
    Some((b.tx, sheet))
}

fn zti_site_part(b: &mut Builder) -> Option<ElementId> {
    use creabim_core::visibility::Category;
    let there = b.find(|_, v| crate::ztisite::is_plan(v));
    if let Some(sheet) = there.and_then(|v| sheet_with(&b.m, v)) {
        // its legend beside it, unless it is there or was taken off
        if b.find(|_, v| crate::ztisite::is_legend(v)).is_none() {
            let legend = zti_site_legend(b, None);
            let at = crate::sheet::free_spot(&b.m, sheet, legend);
            lay_on(b, sheet, legend, at);
        }
        return Some(sheet);
    }
    // the architect's site plan and its sheet first
    if site_view(b, ElementId::NIL).is_none() {
        let (tx, _) = site_plan_sheet(&b.m)?;
        for op in tx.ops {
            let mut one = Transaction::new("one");
            one.ops.push(op.clone());
            if one.apply(&mut b.m).is_ok() {
                b.tx.ops.push(op);
            }
        }
    }
    let from = site_view(b, ElementId::NIL)?;
    let plan = match there {
        Some(v) => v,
        None => {
            let Some(ElementKind::View(v)) = b.m.get(from).map(|e| e.kind.clone()) else {
                return None;
            };
            let mut v = v;
            v.browser_order = None;
            v.trade = Some(creabim_core::viewmodes::Trade::Plumbing);
            // its networks, pipes and own dimensions, whatever the
            // architect hides in his
            for c in [
                Category::Pipes,
                Category::Networks,
                Category::Sketches,
                Category::Dimensions,
                Category::Tags,
                Category::Notes,
            ] {
                v.hidden.set_category(c, false);
            }
            let id = b.view(format!("{} ZTI", tr("Site plan")), v);
            shown_as_in(b, from, id);
            id
        }
    };
    let arch_legend = b.find(|_, v| v.site_legend && v.trade.is_none());
    let legend = b
        .find(|_, v| crate::ztisite::is_legend(v))
        .unwrap_or_else(|| zti_site_legend(b, arch_legend));
    let mut n = 0;
    let part = "S01_ZTI";
    let number = loop {
        n += 1;
        let key = format!("{part}_{n:03}_");
        let taken =
            b.m.iter()
                .any(|e| matches!(&e.kind, ElementKind::Sheet(s) if s.number.starts_with(&key)));
        if !taken {
            break format!("{key}SIT");
        }
    };
    let title = tr("Site plan");
    // laid out as the architect's sheet: the paper, the plan's place and
    // its crop; the legend where his legend and tables are
    let laid = b.m.iter().find_map(|e| match &e.kind {
        ElementKind::Viewport(vp) if vp.view == from => Some(vp.clone()),
        _ => None,
    });
    let like = laid
        .as_ref()
        .and_then(|vp| match b.m.get(vp.sheet).map(|e| &e.kind) {
            Some(ElementKind::Sheet(s)) => Some(s.clone()),
            _ => None,
        });
    let (Some(laid), Some(mut like)) = (laid, like) else {
        b.sheet(number, title, &[plan, legend]);
        return sheet_with(&b.m, plan);
    };
    let old = laid.sheet;
    like.number = number;
    // its part's profession, not the architect's
    like.fields.remove("profession");
    let sheet = b.add(Element::new(title, ElementKind::Sheet(like)));
    b.made.sheets += 1;
    let vp = creabim_core::Viewport {
        sheet,
        view: plan,
        ..laid
    };
    b.add(Element::new("Viewport", ElementKind::Viewport(vp)));
    let at = crate::sheet::legend_like(&b.m, old, sheet, legend);
    let vp = crate::sheet::new_viewport(&b.m, sheet, legend, at);
    b.add(Element::new("Viewport", ElementKind::Viewport(vp)));
    // and its north arrow
    let arrows: Vec<Element> =
        b.m.iter()
            .filter(|e| {
                matches!(&e.kind, ElementKind::PaperMark(p) if p.sheet == old
                    && matches!(p.kind, creabim_core::PaperMarkKind::NorthArrow { .. }))
            })
            .cloned()
            .collect();
    for a in arrows {
        copy_to(b, &a, |k| {
            if let ElementKind::PaperMark(p) = k {
                p.sheet = sheet;
            }
        });
    }
    Some(sheet)
}

/// The plumbing's site legend, its columns as wide as the architect's.
fn zti_site_legend(b: &mut Builder, like: Option<ElementId>) -> ElementId {
    let mut v = View::schedule(ScheduleCategory::ServicesLegend);
    v.site_legend = true;
    v.trade = Some(creabim_core::viewmodes::Trade::Plumbing);
    if let Some(ElementKind::View(a)) = like.and_then(|l| b.m.get(l)).map(|e| &e.kind) {
        v.column_widths = a.column_widths.clone();
    }
    b.view(format!("{} ZTI", tr("Site plan legend")), v)
}

/// A copy of `e`, changed by `f`, added.
fn copy_to(b: &mut Builder, e: &Element, f: impl Fn(&mut ElementKind)) -> ElementId {
    let mut c = Element::new(e.name.clone(), e.kind.clone());
    let id = c.id;
    f(&mut c.kind);
    c = Element {
        id,
        kind: c.kind,
        source: None,
        ..e.clone()
    };
    b.add(c)
}

/// What the site plan `from` shows of what is chosen drawing by drawing,
/// shown in `to` too: the references and the site objects told to be in
/// it; the texts, tags and drafted lines it draws copied (not the tags
/// of rooms and heating a site plan leaves out), its dimensions left out.
fn shown_as_in(b: &mut Builder, from: ElementId, to: ElementId) {
    let drawn: std::collections::HashSet<ElementId> = view_drawing(&b.m, from)
        .map(|d| d.items.iter().map(|i| i.id()).collect())
        .unwrap_or_default();
    let all: Vec<Element> = b.m.iter().cloned().collect();
    for e in &all {
        match &e.kind {
            ElementKind::Reference(r) if r.shown_in.contains(&from) => b.edit(e.id, |e| {
                if let ElementKind::Reference(r) = &mut e.kind {
                    r.shown_in.push(to);
                }
            }),
            ElementKind::Object(o) if o.drawings.as_ref().is_some_and(|d| d.contains(&from)) => b
                .edit(e.id, |e| {
                    if let ElementKind::Object(o) = &mut e.kind {
                        o.drawings.get_or_insert_with(Vec::new).push(to);
                    }
                }),
            ElementKind::Note(n) if n.view == from && drawn.contains(&e.id) => {
                copy_to(b, e, |k| {
                    if let ElementKind::Note(n) = k {
                        n.view = to;
                    }
                });
            }
            ElementKind::Tag(t) if t.view == from && drawn.contains(&e.id) => {
                copy_to(b, e, |k| {
                    if let ElementKind::Tag(t) = k {
                        t.view = to;
                    }
                });
            }
            ElementKind::Detail(d) if d.view == from && drawn.contains(&e.id) => {
                copy_to(b, e, |k| {
                    if let ElementKind::Detail(d) = k {
                        d.view = to;
                    }
                });
            }
            _ => {}
        }
    }
}

/// The house a new project's sections and elevations are set round, m.
const FRAME: DVec2 = DVec2::new(10.0, 8.0);

fn set(model: &Model, frame: bool) -> Option<(Transaction, Made)> {
    let walls: Vec<&creabim_core::Wall> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) => Some(w),
            _ => None,
        })
        .collect();
    // a frame is for a project with nothing built yet
    let frame = frame && walls.is_empty();
    let (lo, hi) = if frame {
        (DVec2::ZERO, FRAME)
    } else {
        let first = walls.first()?.start;
        walls
            .iter()
            .flat_map(|w| [w.start, w.end])
            .fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p)))
    };
    let mid = (lo + hi) / 2.0;
    let mut b = Builder {
        m: model.clone(),
        tx: Transaction::new("Drawing set"),
        made: Made::default(),
        fixed: false,
    };
    // the storeys: those with walls of their own, from the lowest up
    let storeys: Vec<(ElementId, String, f64)> = levels::sorted(model)
        .into_iter()
        .filter(|(id, ..)| frame || walls.iter().any(|w| w.level == *id))
        .map(|(id, name, l)| (id, name, l.elevation))
        .collect();
    let (bottom, top) = (storeys.first()?.clone(), storeys.last()?.clone());
    let plain = |v: &View| {
        !v.ceiling_plan
            && v.graphics.range.is_storey()
            && DisplayMode::of(v) == DisplayMode::Architecture
            && !v.fire_zones
    };
    // the architect's plan of a storey, without the trades' pipes
    let plan_of = |b: &mut Builder, level: ElementId, name: &str, z: f64| {
        let pipes = creabim_core::visibility::Category::Pipes;
        let found = b.find(|_, v| {
            matches!(v.kind, ViewKind::Plan { level: l, .. } if l == level) && plain(v)
        });
        let Some(id) = found else {
            let mut v = levels::plan_of(&b.m, level, z);
            v.hidden.set_category(pipes, true);
            return b.view(levels::plan_name(name), v);
        };
        if let Some(old) = b.m.get(id).cloned() {
            let mut now = old.clone();
            if let ElementKind::View(x) = &mut now.kind {
                x.hidden.set_category(pipes, true);
            }
            if now != old {
                let one = Transaction::new("one").replace(old.clone(), now.clone());
                if one.apply(&mut b.m).is_ok() {
                    let tx = std::mem::replace(&mut b.tx, Transaction::new(""));
                    b.tx = tx.replace(old, now);
                    b.fixed = true;
                }
            }
        }
        id
    };
    let schedule = |b: &mut Builder, c: ScheduleCategory, name: &str| {
        b.find(|_, v| matches!(v.kind, ViewKind::Schedule { category, .. } if category == c))
            .unwrap_or_else(|| b.view(tr(name), View::schedule(c)))
    };
    let mut n = 0;
    let number = |part: &str, kind: &str, n: &mut usize| {
        *n += 1;
        format!("{part}_{:03}_{kind}", *n)
    };

    // C: the site, seen from above
    site_part(&mut b, bottom.0);

    // D S01 ASR: foundations, a plan a storey, the roof, sections,
    // elevations, the lists of windows and doors
    let asr = "S01_ASR";
    let footing_level = model.iter().find_map(|e| match &e.kind {
        ElementKind::Footing(f) => Some(f.plan_level(model)),
        _ => None,
    });
    if let Some((id, name, l)) = footing_level.and_then(|id| {
        levels::sorted(model)
            .into_iter()
            .find(|l| l.0 == id && l.0 != bottom.0)
    }) {
        let v = plan_of(&mut b, id, &name, l.elevation);
        let legend = foundations_legend(&mut b, id, &name);
        b.sheet(number(asr, "VYZ", &mut n), tr("Foundations"), &[v, legend]);
    }
    // a foundations sheet made before (or by hand): its legend of
    // materials goes on it beside the plan, once
    let vyz = b.m.iter().find_map(|e| match &e.kind {
        ElementKind::Sheet(s) if s.number.contains("_VYZ") => footing_level.map(|l| (e.id, l)),
        _ => None,
    });
    if let Some((sheet, level)) = vyz {
        let name = b.m.get(level).map(|e| e.name.clone()).unwrap_or_default();
        let legend = foundations_legend(&mut b, level, &name);
        // with KARI mesh laid in a base slab, its list beside the legend
        // (George 2026-11-27)
        let kari = (!creabim_core::kari::laid(model).is_empty())
            .then(|| schedule(&mut b, ScheduleCategory::KariList, "KARI mesh list"));
        for view in std::iter::once(legend).chain(kari) {
            let placed = b.m.iter().any(|e| {
                matches!(&e.kind, ElementKind::Viewport(vp) if vp.sheet == sheet && vp.view == view)
            });
            if !placed {
                let at = crate::sheet::free_spot(&b.m, sheet, view);
                let vp = crate::sheet::new_viewport(&b.m, sheet, view, at);
                b.add(Element::new("Viewport", ElementKind::Viewport(vp)));
                b.fixed = true;
            }
        }
    }
    // the excavation plan, on no sheet
    if let Some((name, v)) = excavation_view(&b.m) {
        b.view(name, v);
    }
    let (mut above, mut below) = (0, storeys.iter().filter(|s| s.2 < -1.0).count() + 1);
    // each storey's code and its plan
    let mut plans = vec![];
    for (id, name, z) in &storeys {
        let code = if *z < -1.0 {
            below -= 1;
            format!("P{below:02}")
        } else {
            above += 1;
            format!("N{above:02}")
        };
        let v = plan_of(&mut b, *id, name, *z);
        // the storey's rooms with their finishes, once it has rooms
        let rooms = (frame
            || model
                .iter()
                .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.level == *id)))
        .then(|| {
            b.find(|_, v| {
                matches!(v.kind, ViewKind::Schedule { category, .. }
                        if category == ScheduleCategory::RoomLegend)
                    && v.of_level == Some(*id)
            })
            .unwrap_or_else(|| {
                let mut v = View::schedule(ScheduleCategory::RoomLegend);
                v.of_level = Some(*id);
                b.view(format!("{} {name}", tr("Legend of rooms")), v)
            })
        });
        // the materials the storey's plan cuts, once it cuts one
        let materials = (frame || !crate::matlegend::rows_of(model, Some(*id), &[]).is_empty())
            .then(|| {
                b.find(|_, v| {
                    matches!(v.kind, ViewKind::Schedule { category, .. }
                        if category == ScheduleCategory::MaterialLegend)
                        && v.of_level == Some(*id)
                })
                .unwrap_or_else(|| {
                    let mut v = View::schedule(ScheduleCategory::MaterialLegend);
                    v.of_level = Some(*id);
                    b.view(format!("{} {name}", tr("Legend of materials")), v)
                })
            });
        b.sheet(
            number(asr, &code, &mut n),
            format!("{} {name}", tr("Floor plan")),
            &std::iter::once(v)
                .chain(rooms)
                .chain(materials)
                .collect::<Vec<_>>(),
        );
        plans.push((*id, name.clone(), code, v));
    }
    one_legend_a_storey(&mut b);
    if model.iter().any(|e| matches!(e.kind, ElementKind::Roof(_))) {
        let roof = b
            .find(|_, v| v.graphics.range.from_above && v.scale <= 150.0)
            .unwrap_or_else(|| {
                let mut v = View::plan(top.0);
                v.graphics.range.from_above = true;
                b.view(tr("Roof plan"), v)
            });
        // beside it the table of sheet-metal items and the roof's figures
        // (George 2026-12-14), made with the sheet: a sheet made before
        // gets it from flashingtable::roof_sheet_table
        let no = number(asr, "VYS", &mut n);
        let made =
            b.m.iter()
                .any(|e| matches!(&e.kind, ElementKind::Sheet(s) if s.number == no));
        let mut on = vec![roof];
        if !made {
            let table = b
                .find(|_, v| {
                    matches!(v.kind, ViewKind::Schedule { category, .. }
                        if category == ScheduleCategory::FlashingTable)
                })
                .unwrap_or_else(|| {
                    let v = crate::flashingtable::new_view(&b.m);
                    b.view(tr("Table of sheet-metal items"), v)
                });
            on.push(table);
        }
        b.sheet(no, tr("Roof plan"), &on);
    }
    let pad = 2.0;
    let mut sections: Vec<ElementId> =
        b.m.iter()
            .filter_map(|e| match &e.kind {
                ElementKind::View(v)
                    if v.callout.is_none()
                        && matches!(v.kind, ViewKind::Section { cut: true, .. })
                        && !crate::excavplan::is_section(v) =>
                {
                    Some(e.id)
                }
                _ => None,
            })
            .collect();
    if sections.is_empty() {
        for (name, a, c) in [
            (
                "Section A-A",
                DVec2::new(mid.x, lo.y - pad),
                DVec2::new(mid.x, hi.y + pad),
            ),
            (
                "Section B-B",
                DVec2::new(lo.x - pad, mid.y),
                DVec2::new(hi.x + pad, mid.y),
            ),
        ] {
            sections.push(b.view(tr(name), View::section(a, c, 30.0, true)));
        }
    }
    // the sections carry the legend of materials too, as the office's
    // ASR_006 does: of what they cut, and the build-ups of what they cut
    // (George 2026-12-12)
    let materials =
        (frame || !crate::matlegend::rows(model).is_empty()).then(|| sections_legend(&mut b));
    let build_ups = (frame || !crate::buildups::build_ups(model, None).is_empty())
        .then(|| build_ups_table(&mut b));
    b.sheet(
        number(asr, "REZ", &mut n),
        tr("Sections"),
        &sections
            .iter()
            .copied()
            .chain(materials)
            .chain(build_ups)
            .collect::<Vec<_>>(),
    );
    let mut elevations: Vec<ElementId> =
        b.m.iter()
            .filter_map(|e| match &e.kind {
                ElementKind::View(v)
                    if v.callout.is_none()
                        && matches!(v.kind, ViewKind::Section { cut: false, .. }) =>
                {
                    Some(e.id)
                }
                _ => None,
            })
            .collect();
    if elevations.is_empty() {
        let (l, h) = (lo - DVec2::splat(pad), hi + DVec2::splat(pad));
        // each looks to the left of its line: at the house
        for (name, a, c) in [
            (
                "South elevation",
                DVec2::new(l.x, l.y),
                DVec2::new(h.x, l.y),
            ),
            ("East elevation", DVec2::new(h.x, l.y), DVec2::new(h.x, h.y)),
            (
                "North elevation",
                DVec2::new(h.x, h.y),
                DVec2::new(l.x, h.y),
            ),
            ("West elevation", DVec2::new(l.x, h.y), DVec2::new(l.x, l.y)),
        ] {
            elevations.push(b.view(tr(name), View::section(a, c, 30.0, false)));
        }
    }
    // and beside them the legend of the surface finishes they show
    // (George 2026-12-24)
    let finishes = b
        .find(|_, v| crate::finishlegend::is_legend(v))
        .unwrap_or_else(|| {
            b.view(
                tr("Legend of surface finishes"),
                View::schedule(ScheduleCategory::FinishLegend),
            )
        });
    elevations.push(finishes);
    b.sheet(number(asr, "POH", &mut n), tr("Elevations"), &elevations);
    for (kind, category, name) in [
        (
            OpeningKind::Window,
            ScheduleCategory::WindowList,
            "Window list",
        ),
        (OpeningKind::Door, ScheduleCategory::DoorList, "Door list"),
    ] {
        if frame
            || model
                .iter()
                .any(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == kind))
        {
            // a long list page by page, each on its own sheet (Okná 1,
            // Okná 2); a list already set whole stays whole
            let whole = b.find(|_, v| {
                matches!(v.kind, ViewKind::Schedule { category: c, .. } if c == category)
                    && v.page.is_none()
            });
            let split = crate::joinerylist::pages(model, kind);
            if split.len() < 2 {
                let v = schedule(&mut b, category, name);
                b.list_sheet(number(asr, "VVZ", &mut n), tr(name), v);
            } else {
                // the whole list grown too long: its sheet takes the first
                // page
                if let Some(id) = whole {
                    let title = format!("{} 1", tr(name));
                    b.edit(id, |e| {
                        e.name = title.clone();
                        if let ElementKind::View(v) = &mut e.kind {
                            v.page = Some(1);
                        }
                    });
                    let sheets: Vec<ElementId> =
                        b.m.iter()
                            .filter_map(|e| match &e.kind {
                                ElementKind::Viewport(vp) if vp.view == id => Some(vp.sheet),
                                _ => None,
                            })
                            .collect();
                    for sh in sheets {
                        b.edit(sh, |e| e.name = title.clone());
                    }
                }
                for page in 1..=split.len() as u32 {
                    let title = format!("{} {page}", tr(name));
                    let v = b
                        .find(|_, v| {
                            matches!(v.kind, ViewKind::Schedule { category: c, .. } if c == category)
                                && v.page == Some(page)
                        })
                        .unwrap_or_else(|| {
                            let mut v = View::schedule(category);
                            v.page = Some(page);
                            b.view(title.clone(), v)
                        });
                    // a number taken by another sheet: this page's after it
                    let mut no = number(asr, "VVZ", &mut n);
                    let shown =
                        b.m.iter()
                            .any(|e| matches!(&e.kind, ElementKind::Viewport(vp) if vp.view == v));
                    let taken = |b: &Builder, no: &str| {
                        b.m.iter()
                            .any(|e| matches!(&e.kind, ElementKind::Sheet(s) if s.number == no))
                    };
                    if !shown && taken(&b, &no) {
                        no = format!("{no}_{page}");
                    }
                    if !shown {
                        b.list_sheet(no, title, v);
                    }
                }
            }
        }
    }
    // the system lintels placed by hand, listed
    if model.iter().any(creabim_core::masonry::is_lintel) {
        let v = schedule(&mut b, ScheduleCategory::LintelList, "Lintel list");
        b.sheet(number(asr, "VVZ", &mut n), tr("Lintel list"), &[v]);
    }

    // the roof framing drawing (výkres krovu, George 2026-12-06): a blind
    // plan with the krov or the trusses, its marks, and the list of
    // timber beside it, once a roof or roof timber is drawn; numbered
    // after the other ASR sheets, so theirs stay as they were
    let krov = b
        .find(|_, v| crate::krovplan::is_roof_framing(v))
        .or_else(|| {
            let made = crate::krovplan::view_with_marks(&b.m)?;
            let mut it = made.into_iter();
            let view = it.next()?;
            b.made.views += 1;
            let id = b.add(view);
            for m in it {
                b.add(m);
            }
            Some(id)
        });
    if let Some(krov) = krov {
        let placed =
            b.m.iter()
                .any(|e| matches!(&e.kind, ElementKind::Viewport(vp) if vp.view == krov));
        if !placed {
            let timber = schedule(&mut b, ScheduleCategory::TimberList, "Timber list");
            let mut no = number(asr, "VYS", &mut n);
            while b
                .m
                .iter()
                .any(|e| matches!(&e.kind, ElementKind::Sheet(s) if s.number == no))
            {
                no = number(asr, "VYS", &mut n);
            }
            b.sheet(no, tr(crate::krovplan::NAME), &[krov, timber]);
        }
    }

    // D S01 ZTI and VYK: a services plan a storey with the legend
    let object = |pick: &dyn Fn(&str) -> bool| {
        model.iter().any(|e| {
            matches!(e.kind, ElementKind::Object(_))
                && fixture::family_of(model, e).is_some_and(pick)
        })
    };
    // the underfloor heating's own pipes go with its drawing
    let pipes = model
        .iter()
        .any(|e| matches!(e.kind, ElementKind::Pipe(_)) && !creabim_core::mep::is_ufh(e));
    let plumbing = pipes || !creabim_services::fixturespec::legend(model, None).is_empty();
    let heating = object(&|f| fixture::is_heating(f) || fixture::is_manifold(f))
        || model
            .iter()
            .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.ufh.is_some()));
    use creabim_core::viewmodes::Trade;
    let ducts = model.iter().any(|e| {
        matches!(&e.kind, ElementKind::Pipe(p) if Trade::Ventilation.shows(p.kind())
            && !Trade::Plumbing.shows(p.kind()))
    });
    let wiring = !creabim_core::electrical::devices(model).is_empty();
    for (on, code, trade) in [
        (plumbing, "ZTI", Trade::Plumbing),
        (heating, "VYK", Trade::Heating),
        (ducts, "VZT", Trade::Ventilation),
        (wiring, "ELI", Trade::Electrical),
    ] {
        if !on {
            continue;
        }
        // the trade's own legend; one made before legends were told
        // apart serves water and heating as it did
        let legend = b
            .find(|_, v| {
                matches!(v.kind, ViewKind::Schedule { category, .. }
                    if category == ScheduleCategory::ServicesLegend)
                    && !v.site_legend
                    && !v.fire_zones
                    && (v.trade == Some(trade)
                        || (v.trade.is_none() && matches!(trade, Trade::Plumbing | Trade::Heating)))
            })
            .unwrap_or_else(|| {
                let mut v = View::schedule(ScheduleCategory::ServicesLegend);
                v.trade = Some(trade);
                b.view(format!("{} {code}", tr("Legend")), v)
            });
        let part = format!("S01_{code}");
        let mut n = 0;
        for (level, name, storey, arch) in &plans {
            let title = format!("{name} {code}");
            let v = b
                .find(|e, v| {
                    matches!(v.kind, ViewKind::Plan { level: l, .. } if l == *level)
                        && DisplayMode::of(v) == DisplayMode::Services
                        && e.name == title
                })
                .unwrap_or_else(|| {
                    let mut v = match b.m.get(*arch).map(|e| &e.kind) {
                        Some(ElementKind::View(v)) => v.clone(),
                        _ => View::plan(*level),
                    };
                    v.browser_order = None;
                    v.scale = 50.0;
                    DisplayMode::Services.apply(&mut v);
                    v.trade = Some(trade);
                    b.view(title.clone(), v)
                });
            // one made before trades were told apart takes its trade now
            if let Some(old) = b.m.get(v).cloned() {
                if matches!(&old.kind, ElementKind::View(x) if x.trade.is_none()) {
                    let mut now = old.clone();
                    if let ElementKind::View(x) = &mut now.kind {
                        x.trade = Some(trade);
                    }
                    let one = Transaction::new("one").replace(old.clone(), now.clone());
                    if one.apply(&mut b.m).is_ok() {
                        let tx = std::mem::replace(&mut b.tx, Transaction::new(""));
                        b.tx = tx.replace(old, now);
                    }
                }
            }
            // the trade's take-off on its first sheet, beside the legend
            let list = (n == 0)
                .then(|| {
                    if trade == Trade::Electrical {
                        return Some(schedule(
                            &mut b,
                            ScheduleCategory::ElectricalList,
                            "Electrical list",
                        ));
                    }
                    if crate::tradelists::pipes(&b.m, Some(trade)).rows.is_empty() {
                        return None;
                    }
                    Some(
                        b.find(|_, v| {
                            matches!(v.kind, ViewKind::Schedule { category, .. }
                                if category == ScheduleCategory::PipeList)
                                && v.trade == Some(trade)
                        })
                        .unwrap_or_else(|| {
                            let mut v = View::schedule(ScheduleCategory::PipeList);
                            v.trade = Some(trade);
                            // each trade's whole bill, not its pipes only
                            // (George 2026-12-03)
                            b.view(format!("{} {code}", tr("Bill of materials")), v)
                        }),
                    )
                })
                .flatten();
            // the gas's bill apart, beside the plumber's
            let gas = (n == 0
                && trade == Trade::Plumbing
                && !crate::tradelists::gas(&b.m).rows.is_empty())
            .then(|| schedule(&mut b, ScheduleCategory::GasList, "Gas list"));
            let list: Vec<ElementId> = list.into_iter().chain(gas).collect();
            b.sheet(
                number(&part, storey, &mut n),
                format!("{} {name}", tr("Floor plan")),
                &[v, legend].into_iter().chain(list).collect::<Vec<_>>(),
            );
        }
        // the plumber's developed sections of the drains, a stack each,
        // beside the legend (the office's ZTI.005 Rezy kanalizácie)
        if trade == Trade::Plumbing && !crate::drainsections::sections(&b.m).is_empty() {
            let d = schedule(&mut b, ScheduleCategory::DrainSections, "Drain sections");
            b.sheet(
                number(&part, "REZ", &mut n),
                tr("Drain sections"),
                &[d, legend],
            );
        }
        // and the axonometry of its water supply beside the legend
        if trade == Trade::Plumbing && !crate::wateraxo::pipes(&b.m).is_empty() {
            let d = schedule(
                &mut b,
                ScheduleCategory::WaterAxonometry,
                "Water supply axonometry",
            );
            b.sheet(
                number(&part, "AXO", &mut n),
                tr("Water supply axonometry"),
                &[d, legend],
            );
        }
        // each cesspit drawn and dimensioned on a sheet of its own
        // (George 2026-12-11); one drawn before keeps its sheet
        if trade == Trade::Plumbing {
            for id in crate::cesspitdetail::cesspits(&b.m) {
                if !crate::cesspitdetail::views_of(&b.m, id).is_empty() {
                    continue;
                }
                let Some(view) = crate::cesspitdetail::new_view(&b.m, id) else {
                    continue;
                };
                let name = view.name.clone();
                b.made.views += 1;
                let d = b.add(view);
                b.sheet(number(&part, "ZUM", &mut n), name, &[d]);
            }
            // and each water meter shaft (George 2026-12-14), as the
            // office's ZTI.006_VS
            for id in crate::shaftdetail::shafts(&b.m) {
                if !crate::shaftdetail::views_of(&b.m, id).is_empty() {
                    continue;
                }
                let Some(view) = crate::shaftdetail::new_view(&b.m, id) else {
                    continue;
                };
                let name = view.name.clone();
                b.made.views += 1;
                let d = b.add(view);
                b.sheet(number(&part, "VS", &mut n), name, &[d]);
            }
            // and each Wavin Tegra 425 inspection chamber, as the office's
            // ZTI-2
            for id in crate::tegradetail::chambers(&b.m) {
                if !crate::tegradetail::views_of(&b.m, id).is_empty() {
                    continue;
                }
                let Some(view) = crate::tegradetail::new_view(&b.m, id) else {
                    continue;
                };
                let name = view.name.clone();
                b.made.views += 1;
                let d = b.add(view);
                b.sheet(number(&part, "RS", &mut n), name, &[d]);
            }
            // and each drilled soakaway well (George 2026-12-30)
            for id in crate::welldetail::wells(&b.m) {
                if !crate::welldetail::views_of(&b.m, id).is_empty() {
                    continue;
                }
                let Some(view) = crate::welldetail::new_view(&b.m, id) else {
                    continue;
                };
                let name = view.name.clone();
                b.made.views += 1;
                let d = b.add(view);
                b.sheet(number(&part, "VST", &mut n), name, &[d]);
            }
            // how its pipes are laid in the ground (George 2026-12-14)
            if crate::beddingdetail::view(&b.m).is_none() {
                if let Some(view) = crate::beddingdetail::new_view(&b.m) {
                    let name = view.name.clone();
                    b.made.views += 1;
                    let d = b.add(view);
                    b.sheet(number(&part, "ULO", &mut n), name, &[d]);
                }
            }
            // the long profiles of the water and sewer connections
            if crate::profiledetail::view(&b.m).is_none() {
                if let Some(view) = crate::profiledetail::new_view(&b.m) {
                    let name = view.name.clone();
                    b.made.views += 1;
                    let d = b.add(view);
                    b.sheet(number(&part, "PP", &mut n), name, &[d]);
                }
            }
        }
        // the plumbing's own site plan, where the plot has networks or
        // objects on them (George 2026-12-30)
        if trade == Trade::Plumbing
            && b.find(|_, v| crate::ztisite::is_plan(v)).is_none()
            && !(crate::ztisite::networks(&b.m).is_empty()
                && crate::ztisite::objects(&b.m, None).is_empty())
        {
            zti_site_part(&mut b);
        }
        // the electrician's board diagram on a sheet of its own
        if trade == Trade::Electrical && !creabim_core::electrical::circuits(&b.m).is_empty() {
            let d = schedule(&mut b, ScheduleCategory::BoardDiagram, "Board diagram");
            b.sheet(number(&part, "SCH", &mut n), tr("Board diagram"), &[d]);
        }
        // the heaters: radiators and towel radiators with their fittings
        if trade == Trade::Heating && !crate::tradelists::heaters(&b.m).rows.is_empty() {
            let d = schedule(
                &mut b,
                ScheduleCategory::HeaterList,
                "Heaters and their fittings",
            );
            b.sheet(
                number(&part, "VYK", &mut n),
                tr("Heaters and their fittings"),
                &[d],
            );
        }
        // the floor build-ups under the underfloor heating, to go on its
        // plan's sheet as the sample has them (George 2026-11-30)
        if trade == Trade::Heating && !crate::floorbuildup::build_ups(&b.m).is_empty() {
            schedule(&mut b, ScheduleCategory::FloorBuildUps, "Floor build-up");
        }
        // the plant room's connection scheme, generated from the heat
        // source, cylinders, manifolds and pumps placed (George
        // 2026-12-04, his VYK_002 Kotolna / S01_VYK_002_SCH)
        if trade == Trade::Heating && !crate::heatscheme::scheme(&b.m).is_empty() {
            let d = schedule(
                &mut b,
                ScheduleCategory::HeatingScheme,
                "Plant room connection scheme",
            );
            let placed =
                b.m.iter()
                    .any(|e| matches!(&e.kind, ElementKind::Viewport(vp) if vp.view == d));
            if !placed {
                // a number of the part no sheet has yet
                let taken = |m: &Model, k: usize| {
                    let key = format!("{part}_{k:03}_");
                    m.iter().any(
                        |e| matches!(&e.kind, ElementKind::Sheet(s) if s.number.starts_with(&key)),
                    )
                };
                let mut k = n + 1;
                while taken(&b.m, k) {
                    k += 1;
                }
                b.sheet(
                    format!("{part}_{k:03}_SCH"),
                    tr("Plant room connection scheme"),
                    &[d],
                );
            }
        }
        // the ventilation with heat recovery: its priced take-off
        if trade == Trade::Ventilation
            && !creabim_services::recuperation::bill(&b.m).lines.is_empty()
        {
            let d = schedule(
                &mut b,
                ScheduleCategory::VentilationHrv,
                "VZT – recuperation",
            );
            b.sheet(number(&part, "VYK", &mut n), tr("VZT – recuperation"), &[d]);
        }
    }
    // E PBS: the fire safety plan of each storey whose rooms are given
    // their fire zones, beside its legend and the storey's rooms, as
    // George's sample has them (E00_PBS by annex 24, 2026-12-04)
    let zoned = |level: Option<ElementId>| {
        model.iter().any(|e| {
            matches!(&e.kind, ElementKind::Room(r)
                if !r.fire_zone.trim().is_empty() && level.is_none_or(|l| r.level == l))
        })
    };
    if zoned(None) {
        use creabim_core::viewmodes::Purpose;
        let legend = b
            .find(|_, v| crate::fireplan::is_legend_view(v))
            .unwrap_or_else(|| {
                let mut v = View::schedule(ScheduleCategory::ServicesLegend);
                v.fire_zones = true;
                b.view(tr("Legend PBS"), v)
            });
        let mut n = 0;
        for (level, name, storey, arch) in &plans {
            if !zoned(Some(*level)) {
                continue;
            }
            let v = b
                .find(|_, v| {
                    matches!(v.kind, ViewKind::Plan { level: l, .. } if l == *level)
                        && Purpose::of(v) == Purpose::FireSafety
                })
                .unwrap_or_else(|| {
                    let mut v = match b.m.get(*arch).map(|e| &e.kind) {
                        Some(ElementKind::View(v)) => v.clone(),
                        _ => View::plan(*level),
                    };
                    v.browser_order = None;
                    Purpose::FireSafety.apply(&mut v);
                    b.view(format!("{name} PBS"), v)
                });
            let rooms = b.find(|_, v| {
                matches!(v.kind, ViewKind::Schedule { category, .. }
                    if category == ScheduleCategory::RoomLegend)
                    && v.of_level == Some(*level)
            });
            b.sheet(
                number("E00_PBS", storey, &mut n),
                format!("{} {name}", tr("Floor plan")),
                &[v, legend].into_iter().chain(rooms).collect::<Vec<_>>(),
            );
        }
    }
    // the title pages: the project's own and one before each part
    covers(&mut b, frame);
    // A: the list of all of it, made last so it lists every sheet
    // the material take-off, every material of every construction
    schedule(&mut b, ScheduleCategory::Materials, "Material take-off");
    let list = schedule(&mut b, ScheduleCategory::Documents, "List of documentation");
    list_renumbered(&mut b);
    b.sheet(
        crate::doclist::LIST_NUMBER.into(),
        tr("List of documentation"),
        &[list],
    );
    (b.made != Made::default() || b.fixed).then_some((b.tx, b.made))
}

/// The list of documentation of an older project (`A00_TXT_001`) takes
/// the number annex 24 gives it, so the set makes no second one.
fn list_renumbered(b: &mut Builder) {
    use crate::doclist::{LIST_NUMBER, OLD_LIST_NUMBER};
    let of = |b: &Builder, n: &str| {
        b.m.iter()
            .find(|e| matches!(&e.kind, ElementKind::Sheet(s) if s.number == n))
            .map(|e| e.id)
    };
    if of(b, LIST_NUMBER).is_some() {
        return;
    }
    if let Some(id) = of(b, OLD_LIST_NUMBER) {
        b.edit(id, |e| {
            if let ElementKind::Sheet(s) = &mut e.kind {
                s.number = LIST_NUMBER.into();
            }
        });
    }
}

/// The legend of materials of the sections: one of every storey that
/// stands beside no plan, made when there is none.
fn sections_legend(b: &mut Builder) -> ElementId {
    let found =
        b.m.iter()
            .find(|e| is_sections_legend(&b.m, e))
            .map(|e| e.id);
    found.unwrap_or_else(|| {
        b.view(
            tr("Legend of materials of the sections"),
            View::schedule(ScheduleCategory::MaterialLegend),
        )
    })
}

/// Is `e` a legend of materials for sections: of every storey, standing
/// beside no plan?
fn is_sections_legend(m: &Model, e: &Element) -> bool {
    matches!(&e.kind, ElementKind::View(v)
        if v.callout.is_none()
            && v.of_level.is_none()
            && matches!(v.kind, ViewKind::Schedule { category: ScheduleCategory::MaterialLegend, .. }))
        && crate::matlegend::beside(m, e.id).is_empty()
}

/// The table of build-ups, made when there is none.
fn build_ups_table(b: &mut Builder) -> ElementId {
    b.find(|_, v| {
        matches!(
            v.kind,
            ViewKind::Schedule {
                category: ScheduleCategory::BuildUpLegend,
                ..
            }
        )
    })
    .unwrap_or_else(|| {
        b.view(
            tr("Build-ups of constructions"),
            View::schedule(ScheduleCategory::BuildUpLegend),
        )
    })
}

/// A sheet of sections gets the legend of materials of what its sections
/// cut, and the table of build-ups is there to place (George
/// 2026-12-12): a legend of a storey on a sheet of sections without a
/// plan, or one shared with a plan's sheet (so drawn as that plan's),
/// gives way to the legend of the sections; the legend of the sections
/// and the table of build-ups are made when the model has a cut section
/// and none of them. None when all is so already.
pub fn section_sheet_legends(model: &Model) -> Option<Transaction> {
    let has_section = model.iter().any(|e| {
        matches!(&e.kind, ElementKind::View(v) if v.callout.is_none())
            && crate::section::is_cut_section(model, e.id)
    });
    if !has_section {
        return None;
    }
    let mut b = Builder {
        m: model.clone(),
        tx: Transaction::new("Legend of materials of the sections"),
        made: Made::default(),
        fixed: false,
    };
    let is_plan = |m: &Model, id: ElementId| {
        matches!(m.get(id).map(|e| &e.kind), Some(ElementKind::View(v))
            if matches!(v.kind, ViewKind::Plan { .. })
                && !v.ceiling_plan
                && v.graphics.range.is_storey())
    };
    let is_legend = |m: &Model, id: ElementId| {
        matches!(m.get(id).map(|e| &e.kind), Some(ElementKind::View(v))
            if matches!(v.kind, ViewKind::Schedule { category: ScheduleCategory::MaterialLegend, .. }))
    };
    // the sheets of sections: a cut section on them, no plan
    let mut section_sheets: Vec<ElementId> = vec![];
    for e in model.iter() {
        let ElementKind::Viewport(vp) = &e.kind else {
            continue;
        };
        if crate::section::is_cut_section(model, vp.view) && !section_sheets.contains(&vp.sheet) {
            section_sheets.push(vp.sheet);
        }
    }
    section_sheets.retain(|s| {
        !model.iter().any(|e| {
            matches!(&e.kind, ElementKind::Viewport(vp) if vp.sheet == *s && is_plan(model, vp.view))
        })
    });
    // their legends drawn as a storey's or a plan's: repointed
    let wrong: Vec<Element> = model
        .iter()
        .filter(|e| match &e.kind {
            ElementKind::Viewport(vp) => {
                section_sheets.contains(&vp.sheet)
                    && is_legend(model, vp.view)
                    && !model
                        .get(vp.view)
                        .is_some_and(|x| is_sections_legend(model, x))
            }
            _ => false,
        })
        .cloned()
        .collect();
    let mut fixed = false;
    if !wrong.is_empty() {
        // a legend of the sections not shared with a plan's sheet
        let found = model
            .iter()
            .find(|e| is_sections_legend(model, e))
            .map(|e| e.id);
        let legend = found.unwrap_or_else(|| {
            let mut v = View::schedule(ScheduleCategory::MaterialLegend);
            // the widths the old one was set to on the sheet
            if let Some(ElementKind::Viewport(vp)) = wrong.first().map(|e| &e.kind) {
                if let Some(ElementKind::View(was)) = model.get(vp.view).map(|e| &e.kind) {
                    v.column_widths = was.column_widths.clone();
                }
            }
            b.view(tr("Legend of materials of the sections"), v)
        });
        for old in wrong {
            let mut now = old.clone();
            if let ElementKind::Viewport(x) = &mut now.kind {
                x.view = legend;
            }
            b.tx = std::mem::replace(&mut b.tx, Transaction::new("")).replace(old, now);
        }
        fixed = true;
    }
    // to place: the legend of the sections and the table of build-ups
    if !fixed && !b.m.iter().any(|e| is_sections_legend(&b.m, e)) {
        b.view(
            tr("Legend of materials of the sections"),
            View::schedule(ScheduleCategory::MaterialLegend),
        );
    }
    if !b.m.iter().any(|e| {
        matches!(&e.kind, ElementKind::View(v)
            if matches!(v.kind, ViewKind::Schedule { category: ScheduleCategory::BuildUpLegend, .. }))
    }) {
        b.view(
            tr("Build-ups of constructions"),
            View::schedule(ScheduleCategory::BuildUpLegend),
        );
    }
    (!b.tx.ops.is_empty()).then_some(b.tx)
}

/// A legend of materials for every storey once shared by the plans'
/// sheets: on a sheet with a plan, the storey's own legend takes its
/// place, so a plan lists only what it cuts.
fn one_legend_a_storey(b: &mut Builder) {
    let shared = |m: &Model, id: ElementId| {
        matches!(m.get(id).map(|e| &e.kind), Some(ElementKind::View(v))
            if matches!(v.kind, ViewKind::Schedule { category: ScheduleCategory::MaterialLegend, .. })
                && v.of_level.is_none())
    };
    let plan_level = |m: &Model, id: ElementId| match m.get(id).map(|e| &e.kind) {
        Some(ElementKind::View(v)) if v.graphics.range.is_storey() && v.callout.is_none() => {
            match v.kind {
                ViewKind::Plan { level, .. } => Some(level),
                _ => None,
            }
        }
        _ => None,
    };
    let viewports: Vec<Element> =
        b.m.iter()
            .filter(|e| matches!(&e.kind, ElementKind::Viewport(v) if shared(&b.m, v.view)))
            .cloned()
            .collect();
    for old in viewports {
        let ElementKind::Viewport(vp) = &old.kind else {
            continue;
        };
        let level = b.m.iter().find_map(|e| match &e.kind {
            ElementKind::Viewport(x) if x.sheet == vp.sheet => plan_level(&b.m, x.view),
            _ => None,
        });
        let Some(level) = level else { continue };
        let found = b.find(|_, v| {
            matches!(v.kind, ViewKind::Schedule { category, .. }
                if category == ScheduleCategory::MaterialLegend)
                && v.of_level == Some(level)
        });
        let legend = found.unwrap_or_else(|| {
            let name = b.m.get(level).map(|e| e.name.clone()).unwrap_or_default();
            let mut v = View::schedule(ScheduleCategory::MaterialLegend);
            v.of_level = Some(level);
            // what the shared one was set to keep
            if let Some(ElementKind::View(was)) = b.m.get(vp.view).map(|e| &e.kind) {
                v.column_widths = was.column_widths.clone();
                v.left_out = was.left_out.clone();
                v.notes = was.notes.clone();
            }
            b.view(format!("{} {name}", tr("Legend of materials")), v)
        });
        let mut now = old.clone();
        if let ElementKind::Viewport(x) = &mut now.kind {
            x.view = legend;
        }
        let one = Transaction::new("one").replace(old.clone(), now.clone());
        if one.apply(&mut b.m).is_ok() {
            let tx = std::mem::replace(&mut b.tx, Transaction::new(""));
            b.tx = tx.replace(old, now);
            b.fixed = true;
        }
    }
}

/// The title pages still missing: the project's own, with the picture
/// of the building once there is one to show, and one for each part
/// that has drawings (see [`crate::coverpage`]).
fn covers(b: &mut Builder, frame: bool) {
    use crate::coverpage;
    let has = |m: &Model, part: &str| {
        m.iter().find_map(|e| match &e.kind {
            ElementKind::Sheet(s) if coverpage::cover_of(s) == Some(part) => Some(e.id),
            _ => None,
        })
    };
    let mut parts = vec![coverpage::PROJECT];
    for (key, ..) in coverpage::PARTS.iter() {
        let drawn = b.m.iter().any(|e| {
            matches!(&e.kind, ElementKind::Sheet(s)
                if coverpage::cover_of(s).is_none()
                    && coverpage::number_in(&s.number, key))
        });
        if drawn {
            parts.push(key);
        }
    }
    for part in parts {
        if has(&b.m, part).is_none() {
            let name = if part == coverpage::PROJECT {
                tr("Title page")
            } else {
                format!(
                    "{} {}",
                    tr("Title page"),
                    part.trim_matches('_').trim_end_matches("00")
                )
            };
            b.add(Element::new(
                name,
                ElementKind::Sheet(coverpage::sheet(part)),
            ));
            b.made.sheets += 1;
        }
    }
    // the picture: a view of the building from above at an angle, sized
    // to the frame, once there is a building
    let Some(main) = has(&b.m, coverpage::PROJECT) else {
        return;
    };
    let placed =
        b.m.iter()
            .any(|e| matches!(&e.kind, ElementKind::Viewport(v) if v.sheet == main));
    if placed || frame {
        return;
    }
    let Some(ElementKind::Sheet(sheet)) = b.m.get(main).map(|e| e.kind.clone()) else {
        return;
    };
    let mut v = View::axonometric(35.0, 30.0);
    v.sheet_title.hidden = true;
    v.browser_order = None;
    let view = b.view(tr("Title page picture"), v);
    let Some((lo, hi)) = view_drawing(&b.m, view).and_then(|d| d.bounds()) else {
        return;
    };
    let (blo, bhi) = coverpage::picture_box(&sheet);
    let (room, size) = (bhi - blo - DVec2::splat(4.0), hi - lo);
    let need = (size.x * 1000.0 / room.x).max(size.y * 1000.0 / room.y);
    // the next round scale it fits at
    let scale = [
        20.0, 25.0, 50.0, 75.0, 100.0, 150.0, 200.0, 250.0, 300.0, 400.0, 500.0, 750.0, 1000.0,
        1500.0, 2000.0,
    ]
    .into_iter()
    .find(|s| *s >= need)
    .unwrap_or(need.ceil());
    if let Some(old) = b.m.get(view).cloned() {
        let mut now = old.clone();
        if let ElementKind::View(x) = &mut now.kind {
            x.scale = scale;
        }
        let one = Transaction::new("one").replace(old.clone(), now.clone());
        if one.apply(&mut b.m).is_ok() {
            let tx = std::mem::replace(&mut b.tx, Transaction::new(""));
            b.tx = tx.replace(old, now);
        }
    }
    let vp = crate::sheet::new_viewport(&b.m, main, view, (blo + bhi) / 2.0);
    b.add(Element::new("Viewport", ElementKind::Viewport(vp)));
}

/// A VZT legend for a project drawn before it was made (George
/// 2026-12-14: his VZT sheet had the plan and the take-off, no legend):
/// where no ventilation legend exists yet, one made and laid on each
/// sheet that holds a VZT plan, in a free spot. Once made, it is the
/// designer's to move or take off a sheet; it is never laid again.
pub fn vzt_sheet_legends(model: &Model) -> Option<Transaction> {
    use creabim_core::viewmodes::Trade;
    let is_legend = |v: &View| {
        matches!(
            v.kind,
            ViewKind::Schedule {
                category: ScheduleCategory::ServicesLegend,
                ..
            }
        ) && v.trade == Some(Trade::Ventilation)
            && !v.site_legend
            && !v.fire_zones
    };
    if model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::View(v) if is_legend(v)))
    {
        return None;
    }
    let is_plan = |id: ElementId| {
        matches!(model.get(id).map(|e| &e.kind), Some(ElementKind::View(v))
            if matches!(v.kind, ViewKind::Plan { .. })
                && v.trade == Some(Trade::Ventilation)
                && DisplayMode::of(v) == DisplayMode::Services)
    };
    let mut sheets: Vec<ElementId> = vec![];
    for e in model.iter() {
        if let ElementKind::Viewport(vp) = &e.kind {
            if is_plan(vp.view) && !sheets.contains(&vp.sheet) {
                sheets.push(vp.sheet);
            }
        }
    }
    if sheets.is_empty() {
        return None;
    }
    let mut m = model.clone();
    let mut v = View::schedule(ScheduleCategory::ServicesLegend);
    v.trade = Some(Trade::Ventilation);
    let legend = Element::new(format!("{} VZT", tr("Legend")), ElementKind::View(v));
    let id = legend.id;
    let mut tx = Transaction::new("Legend VZT");
    Transaction::new("one")
        .insert(legend.clone())
        .apply(&mut m)
        .ok()?;
    tx = tx.insert(legend);
    for sheet in sheets {
        // a sheet with no room for it grows by an A4 width at a time, as
        // the office's sheets are (2 x A4, 3 x A4…), up to three
        let mut at = crate::sheet::free_spot_in(&m, sheet, id);
        let mut grown = 0;
        while at.is_none() && grown < 3 {
            let Some(old) = m.get(sheet).cloned() else {
                break;
            };
            let mut now = old.clone();
            if let ElementKind::Sheet(s) = &mut now.kind {
                s.width += 210.0;
            }
            Transaction::new("one")
                .replace(old.clone(), now.clone())
                .apply(&mut m)
                .ok()?;
            tx = tx.replace(old, now);
            grown += 1;
            at = crate::sheet::free_spot_in(&m, sheet, id);
        }
        let at = at.unwrap_or_else(|| crate::sheet::free_spot(&m, sheet, id));
        let vp = Element::new(
            "Viewport",
            ElementKind::Viewport(crate::sheet::new_viewport(&m, sheet, id, at)),
        );
        Transaction::new("one")
            .insert(vp.clone())
            .apply(&mut m)
            .ok()?;
        tx = tx.insert(vp);
    }
    Some(tx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::Document;

    fn numbers(m: &Model) -> Vec<String> {
        let mut v: Vec<String> = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Sheet(s) if crate::coverpage::cover_of(s).is_none() => {
                    Some(s.number.clone())
                }
                _ => None,
            })
            .collect();
        v.sort();
        v
    }

    /// George 2026-12-21 "neviem vytvorit vykres situacia": the site
    /// plan's drawing alone, with no wall drawn; asked again it only opens;
    /// with the site plan deleted and its sheet left, back on that sheet.
    #[test]
    fn the_site_plan_drawing_alone() {
        let mut doc = Document::new();
        let level = creabim_core::Level {
            elevation: 0.0,
            height: 3.0,
        };
        doc.commit(
            Transaction::new("Levels").insert(Element::new("1. NP", ElementKind::Level(level))),
        )
        .unwrap();
        let (tx, sheet) = site_plan_sheet(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        assert_eq!(numbers(doc.model()), ["C00_SIT_001"]);
        let (tx, again) = site_plan_sheet(doc.model()).unwrap();
        assert!(tx.ops.is_empty());
        assert_eq!(again, sheet);

        // the site plan deleted with its viewport, the sheet left
        let site = |m: &Model| {
            m.iter().find_map(|e| match &e.kind {
                ElementKind::View(v) if v.graphics.range.is_site() => Some(e.clone()),
                _ => None,
            })
        };
        let view = site(doc.model()).unwrap();
        let tx = Transaction::new("Delete").remove_cascade(doc.model(), view.id);
        doc.commit(tx).unwrap();
        let (tx, again) = site_plan_sheet(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        assert_eq!(again, sheet);
        assert_eq!(numbers(doc.model()), ["C00_SIT_001"]);
        assert!(sheet_with(doc.model(), site(doc.model()).unwrap().id) == Some(sheet));

        // a map put in while there was no site plan in it: shown there too
        let map = creabim_core::Reference::new(
            creabim_core::RefSource::Dxf {
                path: "situacia.dxf".into(),
                unit: Some(1.0),
            },
            vec![],
        );
        let map = Element::new("Map", ElementKind::Reference(map));
        let id = map.id;
        doc.commit(Transaction::new("Map").insert(map)).unwrap();
        let info = creabim_core::ProjectInfo {
            map_group: vec![id],
            ..Default::default()
        };
        let tx = creabim_core::set_project(doc.model(), info);
        doc.commit(tx).unwrap();
        let (tx, _) = site_plan_sheet(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        let shown = match &doc.model().get(id).unwrap().kind {
            ElementKind::Reference(r) => r.shown_in.clone(),
            _ => unreachable!(),
        };
        assert_eq!(shown, [site(doc.model()).unwrap().id]);
    }

    /// The parts with a title page, the project's own first.
    fn covers(m: &Model) -> Vec<String> {
        let mut v: Vec<String> = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Sheet(s) => crate::coverpage::cover_of(s).map(str::to_string),
                _ => None,
            })
            .collect();
        v.sort();
        v
    }

    /// Part A lists every sheet under its part, the text of part B and
    /// the annexes the decree always asks for; its drawing carries the
    /// construction's data over the table.
    #[test]
    fn the_kari_list_goes_on_the_foundations_drawing_of_asr_too() {
        let kari = Element::new(
            "KARI mesh list",
            ElementKind::View(View::schedule(ScheduleCategory::KariList)),
        );
        let steel = Element::new(
            "Steel list",
            ElementKind::View(View::schedule(ScheduleCategory::SteelList)),
        );
        let doors = Element::new(
            "Door list",
            ElementKind::View(View::schedule(ScheduleCategory::DoorList)),
        );
        let (k, s, d) = (kari.id, steel.id, doors.id);
        let m = Model::from_elements([kari, steel, doors]).unwrap();
        // George 2026-12-04: on S01_ASR_001_VYZ beside the legend
        assert!(fits_part(&m, k, Some("ASR")));
        assert!(fits_part(&m, k, Some("STA")));
        assert!(!fits_part(&m, k, Some("ZTI")));
        // the rest of the structure's lists stay with the structure
        assert!(!fits_part(&m, s, Some("ASR")));
        assert!(fits_part(&m, s, Some("STA")));
        assert!(fits_part(&m, d, Some("ASR")));
        assert!(!fits_part(&m, d, Some("STA")));
        assert!(fits_part(&m, s, None));
    }

    #[test]
    fn a_profession_of_annex_24_gets_a_plan_a_storey_on_its_sheets() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let (tx, _) = drawing_set(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        // statics: its structural plans, S01_STA_00n_N0x, in part D.2
        let (tx, made) = profession_set(doc.model(), "STA").unwrap();
        doc.commit(tx).unwrap();
        assert!(made.views > 0 && made.sheets == made.views, "{made:?}");
        let m = doc.model();
        let sta: Vec<String> = numbers(m)
            .into_iter()
            .filter(|n| n.starts_with("S01_STA_"))
            .collect();
        assert_eq!(
            sta.first().map(String::as_str),
            Some("S01_STA_001_N01"),
            "{sta:?}"
        );
        assert!(sta
            .iter()
            .all(|n| part_of(n) == Some("D.2 Structure (STA)")));
        let plans: Vec<&Element> = m
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::View(v) if v.structural))
            .collect();
        assert_eq!(plans.len(), made.views);
        assert!(plans.iter().all(|e| view_part(m, e.id) == Some("STA")));
        assert!(has_profession(m, "STA"));
        // made once: nothing is missing the second time
        assert!(profession_set(m, "STA").is_none());
        // lightning protection: a blind plan of the building to draw on,
        // its own notes shown, in a part of its own
        let (tx, _) = profession_set(doc.model(), "BLZ").unwrap();
        doc.commit(tx).unwrap();
        let m = doc.model();
        let blz = m
            .iter()
            .find(|e| e.name.ends_with(" BLZ"))
            .expect("a BLZ plan");
        let ElementKind::View(v) = &blz.kind else {
            panic!()
        };
        assert_eq!(DisplayMode::of(v), DisplayMode::Blind);
        assert!(!v
            .hidden
            .hides_category(creabim_core::visibility::Category::Notes));
        assert!(v
            .hidden
            .hides_category(creabim_core::visibility::Category::Pipes));
        assert_eq!(view_part(m, blz.id), Some("BLZ"));
        assert!(fits_part(m, blz.id, Some("BLZ")) && !fits_part(m, blz.id, Some("ASR")));
        let n = numbers(m)
            .into_iter()
            .find(|n| n.starts_with("S01_BLZ_"))
            .unwrap();
        assert_eq!(n, "S01_BLZ_001_N01");
        assert_eq!(part_code(&n), Some("BLZ"));
        assert_eq!(part_of(&n), Some("D.9 Bleskozvod a uzemnenie (BLZ)"));
        // medical gases are MED by the decree; an old MPL sheet is there too
        assert_eq!(part_of("S01_MPL_001_N01"), part_of("S01_MED_001_N01"));
        assert_eq!(part_code("S01_MPL_001_N01"), Some("MED"));
        // the site's professions draw on the site plan
        assert!(profession_on_site("KRA") && profession_on_site("PNN"));
        assert!(!profession_on_site("BLZ") && !profession_on_site("STA"));
        // ASR is the drawing set's; a code not in annex 24 is nothing
        assert!(profession_set(m, "ASR").is_none());
        assert!(profession_set(m, "XYZ").is_none());
    }

    #[test]
    fn an_older_list_of_documentation_is_renumbered_not_doubled() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let (tx, _) = drawing_set(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        let sheets = numbers(doc.model()).len();
        let old = doc
            .model()
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Sheet(s) if s.number == "A00_AAA"))
            .unwrap()
            .clone();
        let mut e = old.clone();
        if let ElementKind::Sheet(s) = &mut e.kind {
            s.number = crate::doclist::OLD_LIST_NUMBER.into();
        }
        doc.commit(Transaction::new("old").replace(old, e)).unwrap();
        let (tx, _) = drawing_set(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        let all = numbers(doc.model());
        assert_eq!(all.len(), sheets);
        assert!(all.iter().any(|x| x == "A00_AAA"), "{all:?}");
    }

    #[test]
    fn the_list_of_documentation_lists_every_sheet_by_part() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let (tx, _) = drawing_set(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        let m = doc.model();
        let all = numbers(m);
        assert!(all.iter().any(|x| x == "A00_AAA"), "{all:?}");
        let s = crate::schedule::schedule_by(m, ScheduleCategory::Documents, false);
        assert_eq!(s.listed, all.len());
        let first: Vec<&str> = s.rows.iter().map(|r| r.cells[0].as_str()).collect();
        for n in &all {
            assert!(first.contains(&n.as_str()), "{n} listed");
        }
        assert!(first.contains(&crate::doclist::SUMMARY_NUMBER));
        // parts in the documentation's order: A before C before D before E
        let heads: Vec<&str> = s
            .rows
            .iter()
            .filter(|r| r.group)
            .map(|r| r.cells[0].as_str())
            .collect();
        assert!(heads.len() >= 5, "{heads:?}");
        let mut sorted = heads.clone();
        sorted.sort();
        assert_eq!(heads, sorted);
        // a plan's sheet carries its scale
        let plan = s.rows.iter().find(|r| r.cells[0] == "S01_ASR_001_N01");
        assert!(plan.is_some_and(|r| r.cells[2].starts_with("1:")));
        let list = m
            .iter()
            .find(|e| {
                matches!(&e.kind, ElementKind::View(v)
                    if matches!(v.kind, ViewKind::Schedule { category: ScheduleCategory::Documents, .. }))
            })
            .unwrap();
        let d = view_drawing(m, list.id).unwrap();
        let texts = d
            .items
            .iter()
            .filter(|i| matches!(i, crate::plan::PlanItem::Text { .. }))
            .count();
        assert!(texts > s.rows.len() * 2);
    }

    #[test]
    fn the_set_has_a_sheet_a_drawing_numbered_as_the_decree_names_files() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let before = numbers(doc.model()).len();
        let (tx, made) = drawing_set(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        let m = doc.model();
        let all = numbers(m);
        assert_eq!(all.len() + covers(m).len(), before + made.sheets);
        // a title page for the project and each part drawn
        assert_eq!(covers(m), ["C00_", "_ASR_", "project"]);
        for want in ["C00_SIT_001", "S01_ASR_001_N01", "S01_ASR_002_N02"] {
            assert!(all.iter().any(|x| x == want), "{want} in {all:?}");
        }
        assert!(all.iter().any(|x| x.ends_with("_REZ")));
        assert!(all.iter().any(|x| x.ends_with("_POH")));
        // the sample's own sections and elevations are used, not doubled
        let sections = |m: &Model| {
            m.iter()
                .filter(|e| {
                    matches!(&e.kind, ElementKind::View(v)
                        if matches!(v.kind, ViewKind::Section { .. }))
                })
                .count()
        };
        assert_eq!(sections(m), sections(&creabim_core::sample::sample_house()));
        // every new sheet has its drawing on it, inside the paper
        for e in m.iter() {
            let ElementKind::Viewport(vp) = &e.kind else {
                continue;
            };
            let Some(ElementKind::Sheet(s)) = m.get(vp.sheet).map(|e| &e.kind) else {
                panic!("a viewport without its sheet");
            };
            assert!(vp.center.x > 0.0 && vp.center.x < s.width);
            assert!(vp.center.y > 0.0 && vp.center.y < s.height);
        }
        // made once: nothing is missing the second time
        assert!(drawing_set(m).is_none());
        assert_eq!(part_of("S01_ASR_001_N01"), Some("D.1 Architecture (ASR)"));
        assert_eq!(part_of("C00_SIT_001"), Some("C Site drawings"));
        assert_eq!(part_of("A101"), None);
        // a sheet added to a part: after its last, or its first
        assert_eq!(
            next_in_part(m, "D.1 Architecture (ASR)")
                .as_deref()
                .map(|n| n.starts_with("S01_ASR_0")),
            Some(true)
        );
        assert_eq!(
            next_in_part(m, "D.8 Medical gases (MED)").as_deref(),
            Some("S01_MED_001")
        );
        assert_eq!(next_in_part(m, "no part"), None);
        assert_eq!(
            file_name("24XY456_PSP_01_1111_", "S01_ASR_001_N01", "00").as_deref(),
            Some("24XY456_PSP_01_1111_S01_ASR_001_N01_00")
        );
        assert_eq!(file_name("", "S01_ASR_001_N01", "00"), None);
        assert_eq!(file_name("24XY456_PSP_01_1111", "A101", "00"), None);
    }

    #[test]
    fn a_new_project_starts_with_the_frame_of_its_drawing_set() {
        use creabim_core::Level;
        let mut m = Model::new();
        let mut tx = Transaction::new("t");
        for (name, z) in [("1. NP", 0.0), ("2. NP", 3.0)] {
            tx = tx.insert(Element::new(
                name,
                ElementKind::Level(Level {
                    elevation: z,
                    height: 3.0,
                }),
            ));
        }
        tx.apply(&mut m).unwrap();
        // nothing is drawn: the set by itself waits for walls
        assert!(drawing_set(&m).is_none());
        let (tx, _) = skeleton(&m).unwrap();
        tx.apply(&mut m).unwrap();
        assert_eq!(
            numbers(&m),
            [
                "A00_AAA",
                "C00_SIT_001",
                "S01_ASR_001_N01",
                "S01_ASR_002_N02",
                "S01_ASR_003_REZ",
                "S01_ASR_004_POH",
                "S01_ASR_005_VVZ",
                "S01_ASR_006_VVZ"
            ]
        );
        // title pages, the project's without a picture of nothing yet
        assert_eq!(covers(&m), ["C00_", "_ASR_", "project"]);
        // the architect's plans leave the trades' pipes out
        let plans = m
            .iter()
            .filter(|e| {
                matches!(&e.kind, ElementKind::View(v)
                if matches!(v.kind, ViewKind::Plan { .. })
                    && v.graphics.range.is_storey()
                    && v.hidden.hides_category(creabim_core::visibility::Category::Pipes))
            })
            .count();
        assert_eq!(plans, 2);
        // and it is made once
        assert!(skeleton(&m).is_none());
    }

    #[test]
    fn a_bare_model_gets_its_sections_and_elevations() {
        use creabim_core::{Level, Wall};
        let mut m = Model::new();
        let level = Element::new(
            "1.NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = level.id;
        let mut tx = Transaction::new("t").insert(level);
        for (a, c) in [
            (DVec2::ZERO, DVec2::new(8.0, 0.0)),
            (DVec2::new(8.0, 0.0), DVec2::new(8.0, 6.0)),
            (DVec2::new(8.0, 6.0), DVec2::new(0.0, 6.0)),
            (DVec2::new(0.0, 6.0), DVec2::ZERO),
        ] {
            tx = tx.insert(Element::new(
                "Wall",
                ElementKind::Wall(Wall::new(l, a, c, 0.3, 3.0)),
            ));
        }
        tx.apply(&mut m).unwrap();
        let (tx, made) = drawing_set(&m).unwrap();
        tx.apply(&mut m).unwrap();
        // the site, the plan, two sections, four elevations, the material
        // take-off, the site plan's legend (always, George 2026-11-29),
        // the area data and identification on the site sheet, the list
        // and the picture on the title page, the excavation plan (on no sheet)
        // and the elevations' legend of surface finishes
        assert_eq!(made.views, 16);
        let cover = m
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Sheet(s) if crate::coverpage::cover_of(s) == Some("project")))
            .unwrap();
        let ElementKind::Sheet(sheet) = &cover.kind else {
            unreachable!()
        };
        let (lo, hi) = crate::coverpage::picture_box(sheet);
        let vp = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Viewport(v) if v.sheet == cover.id => Some(v.clone()),
                _ => None,
            })
            .expect("the picture on the title page");
        assert!(
            vp.center.x > lo.x && vp.center.x < hi.x && vp.center.y > lo.y && vp.center.y < hi.y
        );
        assert_eq!(
            numbers(&m),
            [
                "A00_AAA",
                "C00_SIT_001",
                "S01_ASR_001_N01",
                "S01_ASR_002_REZ",
                "S01_ASR_003_POH"
            ]
        );
        // both sections on the one sheet
        let rez = m
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Sheet(s) if s.number.ends_with("REZ")))
            .unwrap()
            .id;
        let on = m
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Viewport(v) if v.sheet == rez))
            .count();
        assert_eq!(on, 2);
    }

    #[test]
    fn a_vzt_sheet_without_a_legend_gets_one_once() {
        use creabim_core::mep::Pipe;
        use creabim_core::viewmodes::Trade;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let duct = Element::new(
            "Duct",
            ElementKind::Pipe(Pipe {
                level,
                system: "VZO".into(),
                start: glam::DVec3::new(0.0, 0.0, 2.5),
                end: glam::DVec3::new(2.0, 0.0, 2.5),
                pipe_type: "VZK".into(),
                nominal_mm: 100.0,
                outer_mm: 100.0,
                inner_mm: 100.0,
                height_mm: None,
                insulation_mm: 30.0,
                insulation_set: true,
                mark: None,
                marks: Vec::new(),
                turn45: None,
                fits: vec![],
            }),
        );
        doc.commit(Transaction::new("t").insert(duct)).unwrap();
        let (tx, _) = drawing_set(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        let is_legend = |e: &Element| {
            matches!(&e.kind, ElementKind::View(v)
                if v.trade == Some(Trade::Ventilation)
                    && matches!(v.kind, ViewKind::Schedule { category: ScheduleCategory::ServicesLegend, .. }))
        };
        // the set has it: nothing to do
        assert!(vzt_sheet_legends(doc.model()).is_none());
        // a project from before: the legend gone
        let gone: Vec<ElementId> = doc
            .model()
            .iter()
            .filter(|e| is_legend(e))
            .map(|e| e.id)
            .collect();
        let tx = Transaction::new("t").remove_all_cascade(doc.model(), &gone);
        doc.commit(tx).unwrap();
        let tx = vzt_sheet_legends(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        let legend = doc.model().iter().find(|e| is_legend(e)).unwrap().id;
        assert!(doc
            .model()
            .iter()
            .any(|e| matches!(&e.kind, ElementKind::Viewport(vp) if vp.view == legend)));
        assert!(vzt_sheet_legends(doc.model()).is_none());
    }
}
