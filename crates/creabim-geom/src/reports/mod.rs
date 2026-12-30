//! The text parts of the documentation as Word documents, in the form
//! and wording of the office's own (George 2026-12-05, samples kept in
//! the project files, `creabim/sprava-vzory/`):
//! - A Zoznam dokumentácie ([`list`]),
//! - B Súhrnná správa ([`summary`]),
//! - the technical reports of plumbing ([`zti`]) and heating ([`vyk`]),
//! - E.1 the fire safety report (`crate::firereport`, set in this look).
//!
//! The wording is the samples'; every figure, product and size comes
//! from the model and its written calculations. What neither gives is
//! left as `[doplniť…]` (highlighted in Word), never guessed. A
//! paragraph the designer writes himself replaces the program's: it is
//! kept in the project ([`creabim_core::ProjectInfo::report_texts`]) by
//! its key, and [`texts`] lists them with what the program would write.

pub mod docx;
pub mod list;
pub mod summary;
pub mod tzb;
pub mod vyk;
pub mod zti;

use creabim_core::{ElementKind, Model, ProjectInfo};
use docx::{Block, Doc, Look, Run};
use std::cell::RefCell;

/// Label and value rows.
pub type Rows = Vec<(String, String)>;

/// What the designer still has to write.
pub const FILL: &str = "[doplniť]";

/// "[doplniť: what]".
pub fn fill(what: &str) -> String {
    format!("[doplniť: {what}]")
}

/// The reports there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Report {
    /// A Zoznam dokumentácie.
    List,
    /// B Súhrnná správa.
    Summary,
    /// D.3 Technická správa, zdravotechnika.
    Zti,
    /// D.4 Technická správa, vykurovanie.
    Vyk,
    /// E.1 Protipožiarna bezpečnosť stavby, technická správa.
    Fire,
}

impl Report {
    pub const ALL: [Report; 5] = [
        Report::List,
        Report::Summary,
        Report::Zti,
        Report::Vyk,
        Report::Fire,
    ];

    /// Its number in the documentation, as annex 24 of decree 60/2025
    /// names the files: the technical reports are number 000 of their
    /// part, before its drawings.
    pub fn number(self) -> &'static str {
        match self {
            Report::List => crate::doclist::LIST_NUMBER,
            Report::Summary => crate::doclist::SUMMARY_NUMBER,
            Report::Zti => "S01_ZTI_000_TXT",
            Report::Vyk => "S01_VYK_000_TXT",
            Report::Fire => crate::firereport::NUMBER,
        }
    }

    /// Its name, Slovak, as the documentation lists it.
    pub fn name(self) -> &'static str {
        match self {
            Report::List => "A. Zoznam dokumentácie",
            Report::Summary => "B. Súhrnná správa",
            Report::Zti => "Technická správa – zdravotechnika (ZTI)",
            Report::Vyk => "Technická správa – vykurovanie (VYK)",
            Report::Fire => "Technická správa – protipožiarna bezpečnosť stavby (PBS)",
        }
    }

    /// A short key, for the command line.
    pub fn key(self) -> &'static str {
        match self {
            Report::List => "list",
            Report::Summary => "summary",
            Report::Zti => "zti",
            Report::Vyk => "vyk",
            Report::Fire => "fire",
        }
    }

    pub fn of_key(key: &str) -> Option<Report> {
        Report::ALL.into_iter().find(|r| r.key() == key)
    }

    /// The report of `model` as a document.
    pub fn doc(self, model: &Model) -> Doc {
        let cx = Ctx::new(model);
        self.build(&cx)
    }

    fn build(self, cx: &Ctx) -> Doc {
        match self {
            Report::List => list::doc(cx),
            Report::Summary => summary::doc(cx),
            Report::Zti => zti::doc(cx),
            Report::Vyk => vyk::doc(cx),
            Report::Fire => fire_doc(cx),
        }
    }

    /// The report as the bytes of a .docx file.
    pub fn docx(self, model: &Model) -> Vec<u8> {
        self.doc(model).bytes()
    }
}

/// A paragraph the designer may write himself: its key, what it is
/// about, and what the program writes in its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Editable {
    pub key: String,
    pub label: String,
    pub default: String,
}

/// The paragraphs of `report` the designer may write himself, in the
/// order of the report.
pub fn texts(model: &Model, report: Report) -> Vec<Editable> {
    let cx = Ctx::new(model);
    let _ = report.build(&cx);
    cx.seen.into_inner()
}

/// The project information as the reports use it: what the designer
/// typed, and where a field is empty what the project itself says
/// (George 2026-12-05: "tie identifikačné údaje, ktoré máme v projekte,
/// treba dopĺňať automaticky"):
/// - the kind of building by decree 59/2025 from the building's name
///   (bytová budova s jedným bytom / rodinný dom: 1111 Jednobytové
///   budovy; s dvoma bytmi: 1112 Dvojbytové budovy; s troma bytmi: 1113
///   Trojbytové budovy),
/// - a new building when no wall, slab or roof is existing or demolished,
/// - the client's right to the plot and to the building: owner, when the
///   plot's owner is the client,
/// - the design team: the responsible designer for the architecture.
pub fn derived(model: &Model) -> ProjectInfo {
    let mut i = model
        .project_info()
        .map(|p| p.1.clone())
        .unwrap_or_default();
    let name = format!("{} {}", i.name, i.building_name).to_lowercase();
    if i.building_kind.trim().is_empty() {
        if name.contains("dvoma bytmi") || name.contains("dvojbytov") {
            i.building_kind = "1112 – Dvojbytové budovy".into();
        } else if name.contains("troma bytmi") || name.contains("trojbytov") {
            i.building_kind = "1113 – Trojbytové budovy".into();
        } else if [
            "jedným bytom",
            "jednym bytom",
            "rodinný dom",
            "rodinny dom",
            "jednobytov",
        ]
        .iter()
        .any(|w| name.contains(w))
        {
            i.building_kind = "1111 – Jednobytové budovy".into();
        }
    }
    let built = model.iter().any(|e| {
        matches!(
            e.kind,
            ElementKind::Wall(_) | ElementKind::Slab(_) | ElementKind::Roof(_)
        )
    });
    let all_new = !model.iter().any(|e| {
        matches!(
            e.kind,
            ElementKind::Wall(_) | ElementKind::Slab(_) | ElementKind::Roof(_)
        ) && matches!(
            e.reno,
            Some(creabim_core::reno::Reno::Existing | creabim_core::reno::Reno::Demolished)
        )
    });
    if i.building_character.trim().is_empty() && built && all_new {
        i.building_character = "Nová stavba".into();
    }
    // Stavebný zákon 25/2025 § 2 ods. 9 (od 1. 1. 2027): a) bytové budovy s najviac troma
    // bytmi, zastavaná plocha ≤ 300 m², najviac dve nadzemné podlažia (aj
    // jedno podzemné a podkrovie); b) individuálna rekreácia ≤ 300 m², jedno
    // nadzemné podlažie
    if i.building_type.trim().is_empty() && built {
        let f = crate::summary::figures(model);
        let kind = i.building_kind.trim();
        let code = creabim_core::project::kind_code(kind);
        let flats = matches!(code, "1111" | "1112" | "1113");
        let leisure = code == "1272";
        let small = f.built_up > 0.0 && f.built_up <= 300.0 && f.below <= 1;
        if small && ((flats && (1..=2).contains(&f.above)) || (leisure && f.above == 1)) {
            i.building_type = "Jednoduchá stavba".into();
        }
    }
    // a new building on its own foundations stands for good
    let founded = model
        .iter()
        .any(|e| matches!(e.kind, ElementKind::Footing(_)));
    if i.permanence.trim().is_empty() && built && all_new && founded {
        i.permanence = "Trvalá stavba".into();
    }
    let client = i.client.trim().to_lowercase();
    let owner = i.land_owner.trim().to_lowercase();
    let first = |s: &str| s.split(',').next().unwrap_or("").trim().to_string();
    let owns = !owner.is_empty() && !client.is_empty() && first(&owner) == first(&client);
    if owns && i.land_relation.trim().is_empty() {
        i.land_relation = "Vlastník".into();
    }
    if owns && all_new && built && i.building_relation.trim().is_empty() {
        i.building_relation = "Vlastník".into();
    }
    if i.team.is_empty() {
        let who = [&i.designer, &i.architect]
            .into_iter()
            .map(|s| s.trim())
            .find(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(who) = who {
            let (first, last) = match who.rsplit_once(' ') {
                Some((f, l)) => (f.to_string(), l.to_string()),
                None => (String::new(), who),
            };
            i.team.push(creabim_core::project::TeamMember {
                first,
                last,
                profession: "ASR".into(),
                ..Default::default()
            });
        }
    }
    i
}

/// The town of an office's contact: what follows its postcode
/// ("917 08 Trnava").
fn office_town(contact: &str) -> Option<String> {
    contact.split(',').map(str::trim).find_map(|part| {
        let digits: String = part
            .chars()
            .take(6)
            .filter(|c| c.is_ascii_digit())
            .collect();
        if digits.len() != 5 {
            return None;
        }
        let rest = part
            .trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ')
            .trim();
        (!rest.is_empty()).then(|| rest.to_string())
    })
}

/// An office contact's parts: "Čajkovského 42, 917 08 Trnava,
/// mark@…, +421 …" → address, e-mail, phone.
struct Contact {
    address: String,
    email: String,
    phone: String,
}

fn contact_parts(contact: &str) -> Contact {
    let mut c = Contact {
        address: String::new(),
        email: String::new(),
        phone: String::new(),
    };
    let mut address = vec![];
    for part in contact.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let digits = part.chars().filter(|c| c.is_ascii_digit()).count();
        let phoneish = part
            .chars()
            .all(|c| c.is_ascii_digit() || " +/()-".contains(c));
        if part.contains('@') && c.email.is_empty() {
            c.email = part.to_string();
        } else if phoneish && digits >= 9 && c.phone.is_empty() {
            c.phone = part.to_string();
        } else {
            address.push(part);
        }
    }
    c.address = address.join(", ");
    c
}

/// "tel.: +421 …, e-mail: …" (what of the two is known).
fn reach(c: &Contact, phone: &str, email: &str) -> String {
    let mut v = vec![];
    if !c.phone.is_empty() {
        v.push(format!("{phone}{}", c.phone));
    }
    if !c.email.is_empty() {
        v.push(format!("{email}{}", c.email));
    }
    v.join(", ")
}

/// The person of an office's name: "Marek Tahotný - Pilon-design" →
/// "Marek Tahotný".
fn office_person(office: &str) -> String {
    let o = office.trim();
    [" – ", " - ", ", "]
        .iter()
        .find_map(|sep| o.split_once(sep).map(|(a, _)| a.trim().to_string()))
        .unwrap_or_else(|| o.to_string())
}

/// "Marek Tahotný" → "Marek TAHOTNÝ", as the .odt signs.
pub fn surname_caps(name: &str) -> String {
    match name.trim().rsplit_once(' ') {
        Some((first, last)) => format!("{first} {}", last.to_uppercase()),
        None => name.trim().to_string(),
    }
}

/// "V Trnave": the town in the locative where the Slovak ending is
/// regular (-ava, -ina, -ra → -e; -ca → -ci); none else.
fn in_town(town: &str) -> Option<String> {
    let t = town.trim();
    let stem = |n: usize| t[..t.len() - n].to_string();
    let loc = if t.ends_with("ava") || t.ends_with("ina") || t.ends_with("ra") {
        format!("{}e", stem(1))
    } else if t.ends_with("ca") {
        format!("{}i", stem(1))
    } else {
        return None;
    };
    // "Vo" before a word starting v/f and a consonant ("Vo Vrútkach")
    let mut ch = loc.chars();
    let (a, b) = (ch.next()?, ch.next()?);
    let vo = "vVfF".contains(a) && !"aáäeéiíoóôuúyý".contains(b.to_ascii_lowercase());
    Some(format!("{} {loc}", if vo { "Vo" } else { "V" }))
}

/// What a report is written with: the model, its project information,
/// and the paragraphs asked for so far (for [`texts`]).
pub struct Ctx<'a> {
    pub model: &'a Model,
    pub info: ProjectInfo,
    seen: RefCell<Vec<Editable>>,
}

impl<'a> Ctx<'a> {
    pub fn new(model: &'a Model) -> Self {
        Ctx {
            model,
            info: derived(model),
            seen: RefCell::new(vec![]),
        }
    }

    /// The paragraph `key`: the designer's own where he wrote it, else
    /// `default`.
    pub fn text(&self, key: &str, label: &str, default: String) -> String {
        let mut seen = self.seen.borrow_mut();
        if !seen.iter().any(|e| e.key == key) {
            seen.push(Editable {
                key: key.into(),
                label: label.into(),
                default: default.clone(),
            });
        }
        match self.info.report_texts.get(key).map(|s| s.trim()) {
            Some(own) if !own.is_empty() => own.to_string(),
            _ => default,
        }
    }

    /// The paragraph `key` as blocks: paragraphs split at empty lines,
    /// lines starting "- " as a list.
    pub fn blocks(&self, key: &str, label: &str, default: String) -> Vec<Block> {
        blocks_of(&self.text(key, label, default))
    }

    /// A value of the project information, or what is to be filled.
    pub fn or_fill(&self, v: &str) -> String {
        or_fill(v)
    }

    /// The construction's name.
    pub fn name(&self) -> String {
        let n = if self.info.name.trim().is_empty() {
            self.info.building_name.trim()
        } else {
            self.info.name.trim()
        };
        or_fill(n)
    }

    /// The client without his address, where the address is written
    /// after the name as well.
    pub fn client_name(&self) -> String {
        let c = self.info.client.trim();
        let a = self.info.client_address.trim();
        if !a.is_empty() {
            if let Some(n) = c.strip_suffix(a) {
                let n = n.trim().trim_end_matches(',').trim();
                if !n.is_empty() {
                    return n.to_string();
                }
            }
        }
        or_fill(c)
    }

    /// The client and his address, once.
    pub fn client_full(&self) -> String {
        let c = self.client_name();
        let a = self.info.client_address.trim();
        if a.is_empty() || self.info.client.contains(a) && c == self.info.client.trim() {
            c
        } else {
            format!("{c}, {a}")
        }
    }

    /// The modern look's page header: "name — zákazka č. 14/2026".
    pub fn modern_header(&self) -> Vec<String> {
        let mut h = vec![self.name()];
        if !self.info.number.trim().is_empty() {
            h.push(format!("zákazka č. {}", self.info.number.trim()));
        }
        h
    }

    /// The classic look's band: the project and the stage in capitals.
    pub fn classic_header(&self) -> Vec<String> {
        vec![
            format!("Projektová dokumentácia – {}", self.name()),
            self.info.status.trim().to_uppercase(),
        ]
    }

    /// The office at the top of the first page, as the new A and B:
    /// "Marek Tahotný – Čajkovského 42, 917 08 Trnava" over "tel.: …,
    /// e-mail: …".
    pub fn office(&self) -> Block {
        let c = contact_parts(&self.info.office_contact);
        let person = office_person(&self.info.office);
        if c.address.is_empty() || person.is_empty() {
            return Block::Office {
                name: or_fill(&self.info.office),
                contact: or_fill(&self.info.office_contact),
            };
        }
        Block::Office {
            name: format!("{person} – {}", c.address),
            contact: reach(&c, "tel.: ", "e-mail: "),
        }
    }

    /// The office as the technical reports' .odt: "Marek TAHOTNÝ -
    /// Pilon-design, Čajkovského 42, 917 08 Trnava" over "mobil : …,
    /// e-mail : …".
    pub fn office_classic(&self) -> Block {
        let c = contact_parts(&self.info.office_contact);
        let office = self.info.office.trim();
        if c.address.is_empty() || office.is_empty() {
            return self.office();
        }
        let person = office_person(office);
        let shown = office.replacen(&person, &surname_caps(&person), 1);
        Block::Office {
            name: format!("{shown}, {}", c.address),
            contact: reach(&c, "mobil : ", "e-mail : "),
        }
    }

    /// Who signs a report of `profession` ("ZTI"): its designer from the
    /// team, else the responsible designer.
    pub fn signer(&self, profession: Option<&str>) -> String {
        if let Some(p) = profession {
            if let Some(m) = self.info.team.iter().find(|m| m.profession.trim() == p) {
                let n = format!("{} {}", m.first.trim(), m.last.trim());
                if !n.trim().is_empty() {
                    return n.trim().to_string();
                }
            }
        }
        for n in [
            &self.info.designer,
            &self.info.architect,
            &self.info.drawn_by,
        ] {
            if !n.trim().is_empty() {
                return n.trim().to_string();
            }
        }
        FILL.into()
    }

    /// Where and when: "V Trnave 12/2025".
    pub fn place_date(&self) -> String {
        // the office's town, from its contact ("…, 917 08 Trnava, …")
        let town = office_town(&self.info.office_contact);
        let place = self.text(
            "podpis.miesto",
            "Miesto podpisu (\"V Trnave\")",
            town.map_or_else(
                || fill("V …"),
                |t| in_town(&t).unwrap_or_else(|| format!("{t},")),
            ),
        );
        format!("{place} {}", or_fill(&self.info.issue_date))
    }

    /// The identification as the new A and B have it.
    pub fn identification(&self) -> Vec<(String, String)> {
        let i = &self.info;
        let place = if i.town.trim().is_empty() {
            &i.address
        } else {
            &i.town
        };
        vec![
            ("Číslo zákazky".into(), or_fill(&i.number)),
            ("ID stavby".into(), or_fill(&i.building_id)),
            ("Názov stavby".into(), self.name()),
            ("Druh stavby".into(), or_fill(&i.building_kind)),
            ("Typ stavby".into(), or_fill(&i.building_type)),
            ("Charakter stavby".into(), or_fill(&i.building_character)),
            ("Trvalosť stavby".into(), or_fill(&i.permanence)),
            ("Miesto stavby".into(), or_fill(place)),
            ("Okres".into(), or_fill(&i.district)),
            ("Katastrálne územie".into(), or_fill(&i.cadastre)),
            ("Číslo parcely".into(), or_fill(&i.parcels)),
            (
                "Číslo listu vlastníctva".into(),
                or_fill(&i.ownership_sheet),
            ),
            ("Stupeň dokumentácie".into(), or_fill(&i.status)),
            ("Investor".into(), self.client_name()),
            ("Adresa investora".into(), or_fill(&i.client_address)),
            ("Právny vzťah k pozemku".into(), or_fill(&i.land_relation)),
            ("Vlastník pozemku".into(), or_fill(&i.land_owner)),
        ]
    }

    /// The identification of the classic reports: of the construction
    /// (1.1) and of the client (1.2).
    pub fn classic_identification(&self) -> (Rows, Rows) {
        let i = &self.info;
        let lower = |s: &str| {
            let mut c = s.trim().chars();
            match c.next() {
                Some(f) => f.to_lowercase().chain(c).collect::<String>(),
                None => String::new(),
            }
        };
        let kind = [lower(&i.building_type), lower(&i.permanence)]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let place = [i.site_name.trim(), i.address.trim()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let building = vec![
            ("ID Stavby".into(), or_fill(&i.building_id)),
            ("Názov stavby".into(), self.name()),
            ("Druh stavby".into(), or_fill(&i.building_kind)),
            ("Typ stavby".into(), or_fill(&kind)),
            ("Miesto stavby".into(), or_fill(&place)),
            ("Okres".into(), or_fill(&i.district)),
            ("Kraj".into(), or_fill(&i.region)),
            ("Katastrálne úz.".into(), or_fill(&i.cadastre)),
            ("Číslo parcely".into(), or_fill(&i.parcels)),
            ("List vlastníctva č.".into(), or_fill(&i.ownership_sheet)),
            ("Stupeň PD".into(), or_fill(&i.status.to_uppercase())),
        ];
        let client = vec![
            ("Stavebník".into(), self.client_full()),
            ("Právny vzťah k pozemku".into(), or_fill(&i.land_relation)),
            (
                "Právny vzťah k stavbe".into(),
                or_fill(&i.building_relation),
            ),
            ("Vlastník pozemku".into(), or_fill(&i.land_owner)),
        ];
        (building, client)
    }

    /// The classic reports' head: band, office, title, the part, and
    /// the identification.
    pub fn classic_head(&self, part: &str) -> Vec<Block> {
        let (building, client) = self.classic_identification();
        vec![
            self.office_classic(),
            Block::Title("TECHNICKÁ  SPRÁVA".into()),
            Block::Subtitle(format!("( časť {part} )")),
            Block::Heading("1) Identifikačné údaje".into()),
            Block::Heading("1.1    Identifikačné údaje stavby".into()),
            Block::KeyValues(building),
            Block::Heading("1.2    Identifikačné údaje stavebníka".into()),
            Block::KeyValues(client),
            Block::PageBreak,
        ]
    }

    /// "„RODINNÝ DOM – NOVOSTAVBA, p. č. 1838/116, Voderady pre
    /// stavebníka …“" of the classic reports' first paragraph.
    pub fn quoted_object(&self) -> String {
        let i = &self.info;
        let mut s = self.name().to_uppercase();
        if !i.parcels.trim().is_empty() {
            s += &format!(", p. č. {}", i.parcels.trim());
        }
        let town = if i.address.trim().is_empty() {
            i.town.trim()
        } else {
            i.address.trim()
        };
        if !town.is_empty() {
            s += &format!(", {town}");
        }
        format!("„{s} pre stavebníka {}“", self.client_full())
    }
}

fn or_fill(v: &str) -> String {
    if v.trim().is_empty() {
        FILL.to_string()
    } else {
        v.trim().to_string()
    }
}

/// Text as blocks: paragraphs at empty lines, "- " lines a list.
pub fn blocks_of(text: &str) -> Vec<Block> {
    let mut out = vec![];
    for chunk in text.split("\n\n") {
        let chunk = chunk.trim_matches('\n');
        if chunk.trim().is_empty() {
            continue;
        }
        let lines: Vec<&str> = chunk.lines().collect();
        if lines.iter().all(|l| l.trim_start().starts_with("- ")) {
            out.push(Block::Bullets(
                lines
                    .iter()
                    .map(|l| vec![Run::plain(l.trim_start()[2..].trim())])
                    .collect(),
            ));
        } else {
            out.push(Block::Para(vec![Run::plain(chunk)]));
        }
    }
    out
}

/// `v` to `d` places with a decimal comma.
pub fn n(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

/// A number in thousands with a space ("73 000").
pub fn thousands(v: f64) -> String {
    let s = format!("{:.0}", v.round());
    let (sign, digits) = match s.strip_prefix('-') {
        Some(d) => ("-", d),
        None => ("", s.as_str()),
    };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    format!("{sign}{out}")
}

/// The fire safety report, its chapters set in the modern look.
fn fire_doc(cx: &Ctx) -> Doc {
    let mut blocks = vec![
        cx.office(),
        Block::Title(format!(
            "{} Požiarna bezpečnosť stavby",
            creabim_core::project::annex_mark(&cx.info, "PBS").unwrap_or_else(|| "E".into())
        )),
        Block::Subtitle("Technická správa".into()),
        Block::Heading("Identifikačné údaje".into()),
        Block::KeyValues(cx.identification()),
    ];
    for c in crate::firereport::report(cx.model) {
        blocks.push(Block::Chapter(c.heading.clone()));
        for p in &c.paragraphs {
            match p.strip_prefix("## ") {
                Some(h) => blocks.push(Block::Sub(h.to_string())),
                None => blocks.push(docx::para(p.clone())),
            }
        }
    }
    let signer = cx
        .info
        .team
        .iter()
        .find(|m| m.profession.trim() == "PBS")
        .map(|m| format!("{} {}", m.first.trim(), m.last.trim()))
        .unwrap_or_else(|| cx.signer(None));
    blocks.push(Block::Signature {
        place_date: cx.place_date(),
        name: signer,
    });
    Doc {
        look: Look::Modern,
        header: cx.modern_header(),
        blocks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_report_is_a_word_document_of_the_house() {
        let m = creabim_core::starter::starter_house();
        for r in Report::ALL {
            let bytes = r.docx(&m);
            assert!(bytes.starts_with(b"PK\x03\x04"), "{r:?}");
            let text = r.doc(&m).text();
            assert!(text.len() > 200, "{r:?}: {text}");
        }
    }

    #[test]
    fn the_designers_own_paragraph_replaces_the_programs() {
        let mut m = creabim_core::starter::starter_house();
        let mut info = m.project_info().map(|(_, p)| p.clone()).unwrap_or_default();
        info.report_texts
            .insert("b.2".into(), "Vlastný popis stavby.".into());
        let tx = match m.project_info().map(|x| x.0) {
            Some(id) => {
                let old = m.get(id).unwrap().clone();
                let mut e = old.clone();
                e.kind = creabim_core::ElementKind::Project(info);
                creabim_core::Transaction::new("i").replace(old, e)
            }
            None => creabim_core::Transaction::new("i").insert(creabim_core::Element::new(
                "Project",
                creabim_core::ElementKind::Project(info),
            )),
        };
        tx.apply(&mut m).unwrap();
        let t = Report::Summary.doc(&m).text();
        assert!(t.contains("Vlastný popis stavby."), "{t}");
        let keys = texts(&m, Report::Summary);
        assert!(keys.iter().any(|e| e.key == "b.2" && !e.default.is_empty()));
    }

    #[test]
    fn what_the_project_knows_is_filled_in() {
        assert_eq!(
            office_town("Čajkovského 42, 917 08 Trnava, mark@x.eu, +421 905 940 271").as_deref(),
            Some("Trnava")
        );
        assert_eq!(office_town("Hlavná 1"), None);
        assert_eq!(in_town("Trnava").as_deref(), Some("V Trnave"));
        assert_eq!(in_town("Senica").as_deref(), Some("V Senici"));
        assert_eq!(in_town("Košice"), None);
        let c = contact_parts("Čajkovského 42, 917 08 Trnava, mark@x.eu, +421 905 940 271");
        assert_eq!(c.address, "Čajkovského 42, 917 08 Trnava");
        assert_eq!(
            reach(&c, "tel.: ", "e-mail: "),
            "tel.: +421 905 940 271, e-mail: mark@x.eu"
        );
        assert_eq!(
            office_person("Marek Tahotný - Pilon-design"),
            "Marek Tahotný"
        );
        assert_eq!(surname_caps("Marek Tahotný"), "Marek TAHOTNÝ");
        let mut m = creabim_core::starter::starter_house();
        let mut info = m.project_info().map(|(_, p)| p.clone()).unwrap_or_default();
        info.name = "Bytová budova s jedným bytom".into();
        info.client = "Ján Novák, Hlavná 1, 917 01 Trnava".into();
        info.land_owner = "Ján Novák, Hlavná 1".into();
        info.designer = "Eva Malá".into();
        let tx = match m.project_info().map(|x| x.0) {
            Some(id) => {
                let old = m.get(id).unwrap().clone();
                let mut e = old.clone();
                e.kind = creabim_core::ElementKind::Project(info);
                creabim_core::Transaction::new("i").replace(old, e)
            }
            None => creabim_core::Transaction::new("i").insert(creabim_core::Element::new(
                "Project",
                creabim_core::ElementKind::Project(info),
            )),
        };
        tx.apply(&mut m).unwrap();
        let d = derived(&m);
        assert_eq!(d.building_kind, "1111 – Jednobytové budovy");
        assert_eq!(d.building_character, "Nová stavba");
        assert_eq!(d.land_relation, "Vlastník");
        assert_eq!(d.building_relation, "Vlastník");
        assert_eq!(d.building_type, "Jednoduchá stavba");
        assert_eq!(
            (d.team[0].first.as_str(), d.team[0].last.as_str()),
            ("Eva", "Malá")
        );
    }

    #[test]
    fn thousands_are_spaced() {
        assert_eq!(thousands(73000.0), "73 000");
        assert_eq!(thousands(197100.4), "197 100");
        assert_eq!(thousands(540.0), "540");
    }
}
