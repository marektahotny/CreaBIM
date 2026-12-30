//! The project's own information: what it is, where, and for whom. One
//! element at most holds it; every field is optional. It fills the
//! sheets' title blocks (under any value a sheet sets itself) and names
//! the project, site and building in IFC exports (A7-5).

use serde::{Deserialize, Serialize};

/// The stages of documentation the Slovak Building Act (25/2025
/// Z. z.) knows, with their codes as file names carry them.
pub const STAGES: [(&str, &str); 9] = [
    ("Stavebný zámer", "SZP"),
    ("Stavebný zámer/Projekt stavby", "SZP/PSP"),
    ("Projekt stavby", "PSP"),
    ("Projekt stavby na ohlásenie", "PSO"),
    ("Vykonávací projekt", "VPP"),
    ("Zmena stavebného zámeru", "SZZ"),
    ("Zmena projektu stavby", "PSZ"),
    ("Dokumentácia skutočného zhotovenia", "DSZ"),
    ("Zjednodušená dokumentácia stavby (pasport stavby)", "ZDS"),
];

/// The code of a stage by its name; none for any other text.
pub fn stage_code(stage: &str) -> Option<&'static str> {
    STAGES
        .iter()
        .find(|(name, _)| *name == stage.trim())
        .map(|s| s.1)
}

/// The classes of buildings and structures (triedy) of the decree
/// 59/2025 Z. z. in the wording of 284/2026 Z. z., in force from
/// 1 January 2027: the four-digit identification code and the name.
pub const BUILDING_KINDS: [(&str, &str); 78] = [
    ("1111", "Jednobytové budovy"),
    ("1112", "Dvojbytové budovy"),
    ("1113", "Trojbytové budovy"),
    ("1120", "Viacbytové budovy"),
    ("1130", "Iné bytové budovy"),
    ("1211", "Hotelové budovy"),
    ("1212", "Iné budovy pre cestovný ruch a ubytovanie"),
    ("1213", "Budovy verejného stravovania"),
    ("1220", "Budovy pre administratívu"),
    ("1230", "Budovy pre obchod a služby"),
    ("1241", "Budovy pre kultúru"),
    ("1242", "Budovy pre cirkev"),
    ("1250", "Budovy pre výchovu a vzdelávanie"),
    ("1260", "Budovy pre zdravotníctvo"),
    ("1271", "Budovy pre šport"),
    ("1272", "Budovy pre rekreáciu"),
    ("1280", "Budovy pre sociálne služby"),
    ("1290", "Iné budovy pre vybavenosť"),
    ("1311", "Budovy potravinárskej výroby"),
    ("1312", "Budovy spracovateľského priemyslu"),
    ("1313", "Iné priemyselné budovy"),
    ("1314", "Sklady"),
    ("1321", "Poľnohospodárske budovy pre rastlinnú výrobu"),
    ("1322", "Poľnohospodárske budovy pre živočíšnu výrobu"),
    ("1323", "Budovy pre lesníctvo a poľovníctvo"),
    ("1330", "Budovy pre inú výrobu"),
    ("1410", "Budovy pre dopravnú infraštruktúru"),
    ("1420", "Budovy pre technickú infraštruktúru"),
    ("2111", "Diaľnice"),
    ("2112", "Cesty I. triedy"),
    ("2113", "Cesty II. triedy a cesty III. triedy"),
    ("2114", "Miestne cesty a účelové cesty"),
    ("2121", "Železničné dráhy"),
    ("2122", "Iné dráhy"),
    (
        "2130",
        "Letiskové stavby a stavby pre letecké pozemné zariadenia",
    ),
    ("2141", "Mosty a mimoúrovňové križovania"),
    ("2142", "Tunely"),
    ("2150", "Iné stavby a zariadenia dopravnej vybavenosti"),
    ("2211", "Prístavy, vodné cesty"),
    (
        "2212",
        "Vodné nádrže, priehrady, odkaliská a iné vodné stavby",
    ),
    ("2213", "Hydromeliorácie"),
    ("2214", "Stavby pre zásobovanie vodou"),
    (
        "2215",
        "Stavby pre odpadové vody a vody z povrchového odtoku",
    ),
    ("2216", "Historické vodohospodárske diela, fontány"),
    ("2311", "Rozvody ropy, plynu a iných chemických látok"),
    ("2312", "Rozvody vody"),
    ("2313", "Kanalizačné a stokové siete"),
    ("2314", "Elektronické komunikačné siete"),
    (
        "2315",
        "Prenosové sústavy a distribučné sústavy elektrickej energie",
    ),
    ("2316", "Rozvody tepla"),
    ("2321", "Stavby energetických zdrojov"),
    (
        "2322",
        "Iné stavby a zariadenia technického vybavenia územia",
    ),
    ("2411", "Banské stavby a ťažobné zariadenia"),
    ("2412", "Stavby chemických zariadení"),
    ("2413", "Stavby ťažkého priemyslu"),
    ("2420", "Nádrže a silá, priemyselné kolóny a veže"),
    ("2430", "Samostatné vonkajšie technologické systémy"),
    ("2511", "Športové ihriská"),
    ("2512", "Iné športové a rekreačné stavby"),
    ("2520", "Stavby pre kultúru"),
    ("2530", "Iné stavby pre vybavenosť"),
    ("3111", "Pripojovacie plynovody"),
    ("3112", "Vodovodné prípojky"),
    ("3113", "Kanalizačné prípojky"),
    ("3114", "Telekomunikačné prípojky"),
    ("3115", "Elektrické prípojky"),
    ("3116", "Tepelné prípojky"),
    ("3211", "Drobné informačné konštrukcie"),
    ("3212", "Ostatné informačné konštrukcie"),
    (
        "3311",
        "Zariadenia na výrobu elektriny z obnoviteľných zdrojov",
    ),
    (
        "3312",
        "Zariadenia na výrobu tepla a chladu z obnoviteľných zdrojov",
    ),
    ("3313", "Nabíjacie stanice pre elektromobily"),
    ("3314", "Iné zmontované výrobky"),
    ("3411", "Terénne úpravy"),
    ("3412", "Vonkajšie úpravy"),
    ("3511", "Drobné stavby prízemné, ak nie sú budovami"),
    ("3512", "Drobné stavby podzemné"),
    (
        "3513",
        "Drobné stavby na zabezpečenie lesnej výroby a poľovníctva, ak nie sú budovami",
    ),
];

/// The codes 284/2026 took out of the decree 59/2025 and what they are
/// called now.
const RETIRED_KINDS: [(&str, &str); 17] = [
    ("1511", "3511"),
    ("1512", "3512"),
    ("2115", "2114"),
    ("2151", "2150"),
    ("2323", "3114"),
    ("2324", "3115"),
    ("2325", "3113"),
    ("2331", "2321"),
    ("2332", "2322"),
    ("2611", "3211"),
    ("2612", "3212"),
    ("2711", "3511"),
    ("2712", "3512"),
    ("2713", "3311, 3312, 3313"),
    ("2720", "2512"),
    ("2811", "3411"),
    ("2812", "3412"),
];

/// The code a kind of building starts with ("1111 – Jednobytové
/// budovy" gives "1111"); empty when it starts with no digit.
pub fn kind_code(kind: &str) -> &str {
    let k = kind.trim();
    let end = k.find(|c: char| !c.is_ascii_digit()).unwrap_or(k.len());
    &k[..end]
}

/// What is wrong with a kind of building's code since 1 January 2027.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KindFault {
    /// The decree has no such class.
    Unknown,
    /// It had until the end of 2026; the codes used now.
    Retired(&'static str),
}

/// Whether the kind of building `kind` is one the decree 59/2025 knows
/// from 1 January 2027. Nothing is said of an empty one.
pub fn kind_fault(kind: &str) -> Option<KindFault> {
    let code = kind_code(kind);
    if kind.trim().is_empty() {
        return None;
    }
    if let Some((_, now)) = RETIRED_KINDS.iter().find(|k| k.0 == code) {
        return Some(KindFault::Retired(now));
    }
    // 2321 and 2322 were the gas and water service pipes and now mean
    // something else: told by the name written with the code
    if kind.to_lowercase().contains("prípojk") {
        match code {
            "2321" => return Some(KindFault::Retired("3111")),
            "2322" => return Some(KindFault::Retired("3112")),
            _ => {}
        }
    }
    (!BUILDING_KINDS.iter().any(|k| k.0 == code)).then_some(KindFault::Unknown)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectInfo {
    /// The project's name ("Maple Lane House").
    pub name: String,
    /// The office's job number.
    pub number: String,
    pub client: String,
    /// Who signs the drawings: the chief architect, who drew them and
    /// the designer responsible (the title block's three names).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub architect: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub drawn_by: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub designer: String,
    /// The plots built on ("1838/116") and their cadastral district.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub parcels: String,
    /// The area of the building plot, m², as the cadastre gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plot_area: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cadastre: String,
    /// The fire separation distances of the building's sides, m: eight,
    /// north first and on clockwise; nothing where none is given. They
    /// are the designer's, read from the norm's tables, and count only
    /// where the sides are given by hand (`fire_distances_by_hand`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fire_distances: Vec<f64>,
    /// Whether the sides' separation distances come from the fire safety
    /// calculation (true) or are typed by hand (false); none in projects
    /// from before it: by hand where any distance was typed (George
    /// 2026-12-15).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire_distances_auto: Option<bool>,
    /// The norms' tables the fire calculations run on, read from the
    /// designer's parameter file and kept with the project.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fire_params: Vec<crate::fireparams::ParamTable>,
    /// The building's structural system for fire (konštrukčný celok,
    /// STN 92 0201-2): "N" non-combustible, "Za"/"Zb" mixed, "Ha"/"Hb"
    /// combustible; empty is not chosen: the fire calculations take it as
    /// non-combustible and say so, the fire safety check asks for it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fire_system: String,
    /// What the fire safety check goes by: new building or change, the
    /// kind of building, its fire equipment.
    #[serde(
        default,
        skip_serializing_if = "crate::firesetup::FireSetup::is_default"
    )]
    pub fire_setup: crate::firesetup::FireSetup,
    /// The fire barriers of mineral wool in an outer insulation that
    /// burns (ETICS of EPS): made automatically unless turned off.
    #[serde(default, skip_serializing_if = "EticsBarriers::is_default")]
    pub etics_barriers: EticsBarriers,
    /// The locality the heat loss and gains take their outside
    /// temperatures from (a row of the climate table among
    /// [`ProjectInfo::fire_params`]); empty is none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub climate_site: String,
    /// The office's logo for the title block: a picture kept with the
    /// project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<Logo>,
    /// The office, and its address and contact, at the head of the
    /// title pages.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub office: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub office_contact: String,
    /// The title pages' heading in place of the stage's own
    /// ("Projektová dokumentácia k stavebnému zámeru").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cover_heading: String,
    /// The documentation's stage, one of [`STAGES`] by its name
    /// ("Projekt stavby").
    pub status: String,
    /// The issue date, as the office writes it.
    pub issue_date: String,
    /// The documentation's revision ("00", "01"...): in the list of
    /// documentation and at the end of exported file names.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub revision: String,
    /// The site's postal address.
    pub address: String,
    pub site_name: String,
    /// Degrees, north positive.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    /// Degrees, east positive.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    /// The project's zero above sea level, metres.
    pub elevation: f64,
    /// Where the project's origin is in S-JTSK (EPSG:5514): east and
    /// north, metres, both negative in Slovakia (Pilon Map Downloader's
    /// bod_pociatku).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sjtsk: Option<[f64; 2]>,
    /// The level the site is modelled on (the map's terrain, its plan "3D
    /// terén"): not a storey, see [`crate::Model::site_level`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_level: Option<crate::ElementId>,
    /// How far true north turns from the drawings' up, degrees anticlockwise.
    pub true_north: f64,
    /// What came down from the map site (Pilon Map Downloader): its
    /// drawings, orthophoto and terrain. They move and turn as one, and
    /// the S-JTSK coordinates with them (see [`crate::mapgroup`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub map_group: Vec<crate::ElementId>,
    /// The map drawing in S-JTSK the coordinates are read from: a model
    /// point's S-JTSK east and north are its point in that drawing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_ref: Option<crate::ElementId>,
    /// The S-JTSK origin and true north as the map came down, kept when the
    /// ground first moves under the building, so Reset the coordinates can
    /// put it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_origin: Option<([f64; 2], f64)>,
    pub building_name: String,
    /// "Dwelling", "Office", "School".
    pub building_use: String,
    /// The highest built-up index the zoning plan allows on the plot
    /// (max. index zastavanosti), as the designer reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_coverage: Option<f64>,
    /// The identification of the construction on the site plan: the
    /// town, district (okres) and region (kraj) of the site, the client's
    /// seat, the plot's owner and its sheet of ownership (list
    /// vlastníctva).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub town: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub district: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub region: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub client_address: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub land_owner: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ownership_sheet: String,
    /// The identification the reports (A, B, technical reports) open
    /// with, as the office's samples (George 2026-12-05): the ID stavby
    /// the information system gives (decree 60/2025 § 7 i)), the kind of
    /// building by the classification of decree 59/2025 ("1111 –
    /// Jednobytové budovy"), its type ("Jednoduchá stavba"), character
    /// ("Nová stavba"), permanence ("Trvalá stavba") and the client's
    /// rights to the plot ("Vlastník") and to the building.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub building_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub building_kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub building_type: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub building_character: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub permanence: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub land_relation: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub building_relation: String,
    /// The design team: who designed which profession, with the number
    /// of their licence (the summary report's "Projektový tím").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub team: Vec<TeamMember>,
    /// The reports' paragraphs the designer wrote himself, by their key
    /// (see `creabim_geom::reports`): they replace the paragraph the
    /// program would write.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub report_texts: std::collections::BTreeMap<String, String>,
    /// The annexes (part E) the documentation has, by their codes in
    /// [`ANNEXES`]; empty: [`DEFAULT_ANNEXES`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub annexes: Vec<String>,
    /// The project's notepad (MU26): notes and to-dos, markdown, kept with
    /// the project and never printed. Read into [`ProjectInfo::pad`] once.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// The notepad's items (MU27): to-dos and notes, each with its text
    /// (the first line its title) and, if wanted, a link to an element or
    /// a view.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pad: Vec<PadItem>,
    /// The building codes the project follows: STN, or ČSN.
    #[serde(skip_serializing_if = "crate::norms::NormSet::is_default")]
    pub norms: crate::norms::NormSet,
    /// The project's own profiles (MU27 block 5), for sweeps.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<crate::profiles::NamedProfile>,
    /// How long masonry walls may run between braces, and the columns put
    /// in them (see [`crate::masonry`]).
    #[serde(skip_serializing_if = "crate::masonry::MasonryRules::boxed_default")]
    pub masonry: Box<crate::masonry::MasonryRules>,
    /// Prices the designer typed for products (George 2026-12-05), kept
    /// with the project: a product's id (a duct's "spiro-100" per metre)
    /// and its price in € without VAT, in place of the catalogue's.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub prices: std::collections::BTreeMap<String, f64>,
    /// The reinforcement's bar marks numbered for the whole project
    /// (George 2026-12-08: one numbering, not per sheet): a bar's key
    /// ([`crate::rebar::Bar::key`]) at index i is mark i + 1. A number
    /// once given stays; a changed bar gets a new one at the end.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bar_numbers: Vec<String>,
}

/// A picture: `width` × `height` pixels, RGBA, stored as text (see
/// `creabim_geom::raster::store_image`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Logo {
    pub width: u32,
    pub height: u32,
    pub rgba: String,
}

/// One designer of the project's team.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TeamMember {
    /// The first name with titles ("Ing. Juraj").
    pub first: String,
    pub last: String,
    /// The profession's code: "ASR", "STA", "ZTI", "VYK", "ELI", "VZT",
    /// "PLY", "PBS", "EHB"…
    pub profession: String,
    /// The number of the licence ("4891*SP*13").
    pub licence: String,
    /// Address, for the technical reports' identification.
    pub address: String,
}

/// The professions of a design team: code and name, as the summary
/// report lists them ("ASR – Architektonicko-stavebné riešenie").
pub const PROFESSIONS: [(&str, &str); 11] = [
    ("ASR", "Architektonicko-stavebné riešenie"),
    ("STA", "Statika"),
    ("ZTI", "Zdravotechnická inštalácia"),
    ("VYK", "Vykurovanie"),
    ("ELI", "Elektroinštalácia"),
    ("VZT", "Vzduchotechnika"),
    ("PLY", "Plynoinštalácia"),
    ("MED", "Medicinálne plyny"),
    ("PBS", "Protipožiarna bezpečnosť stavby"),
    ("EHB", "Energetické hodnotenie budovy"),
    ("SIT", "Situácia a prípojky"),
];

/// The professions of part D as the decree 60/2025 Z. z., annex 24
/// lists them for a file's position 6 ("Členenie časti S01, S02, S03 atď.
/// podľa profesií"), word for word: the code, its table (0 "Profesie –
/// základné", 1 "Profesie – areálové", 2 "Profesie – špecializované")
/// and the name. Medical gases are MED there (CreaBIM wrote MPL before
/// 2026-12-09: [`profession_code`] reads that as MED).
pub const ANNEX24_PROFESSIONS: [(&str, u8, &str); 50] = [
    ("ASR", 0, "Architektonicko-stavebné riešenie"),
    ("STA", 0, "Statika"),
    ("ZTI", 0, "Zdravotechnická inštalácia"),
    ("VYK", 0, "Vykurovanie"),
    ("PLY", 0, "Plynoinštalácia"),
    ("VZT", 0, "Vzduchotechnika a chladenie"),
    ("MAR", 0, "Meranie a regulácia"),
    ("ELI", 0, "Elektroinštalácia"),
    ("BLZ", 0, "Bleskozvod a uzemnenie"),
    (
        "SLP",
        0,
        "Slaboprúdová inštalácia, Štruktúrované káblové rozvody",
    ),
    ("HSP", 0, "Hlasová signalizácia požiaru"),
    ("EPS", 0, "Elektrická požiarna signalizácia"),
    ("SHZ", 0, "Stabilné hasiace zariadenia"),
    ("ODT", 0, "Zariadenie na odvod dymu a tepla"),
    ("USV", 0, "Umelé osvetlenie"),
    ("KRA", 0, "Krajinné, sadové a terénne úpravy"),
    ("DOP", 0, "Dopravné riešenie"),
    ("POD", 0, "Projekt organizácie dopravy"),
    ("TDZ", 0, "Trvalé dopravné značenie"),
    ("DDZ", 0, "Dočasné dopravné značenie"),
    ("PNN", 1, "Elektrická prípojka nízkeho napätia"),
    ("PVN", 1, "Elektrická prípojka vysokého napätia"),
    ("VUO", 1, "Vonkajšie / verejné osvetlenie"),
    ("ARS", 1, "Areálové / miestne rozvody silnoprúdu"),
    (
        "AEK",
        1,
        "Areálové / miestne rozvody elektronických komunikácií",
    ),
    ("REK", 1, "Rozvody elektronických komunikácií"),
    ("VDS", 1, "Vedenia distribučnej sústavy"),
    ("BK", 2, "Betónové konštrukcie"),
    ("OK", 2, "Oceľové konštrukcie"),
    ("SKV", 2, "Systém kontroly vstupu"),
    ("EZS", 2, "Elektrická zabezpečovacia signalizácia"),
    ("UTO", 2, "Uzatvorený televízny okruh (CCIR)"),
    ("HSR", 2, "Hotelový systém riadenia"),
    ("NKS", 2, "Nemocničný komunikačný systém"),
    ("SKR", 2, "Systém riadenia procesov (SRTP, ASRTP, SKR)"),
    ("CRS", 2, "Centrálne riadiace systémy budov (BMS)"),
    ("ADR", 2, "Automatický systém dispečerského riadenia (ASDR)"),
    ("ZDT", 2, "Zdravotnícka technológia"),
    ("RTG", 2, "Projekt radiačnej ochrany"),
    ("MED", 2, "Medicinálne plyny"),
    ("TGZ", 2, "Výrobné technologické zariadenia"),
    ("ETS", 2, "Elektrická stanica"),
    ("PRS", 2, "Prevádzkový rozvod silnoprúdu"),
    ("NZE", 2, "Náhradný zdroj (elektrickej energie)"),
    ("FVZ", 2, "Fotovoltický zdroj (výkon meniča do 10 kW)"),
    ("FVE", 2, "Fotovoltická elektráreň (výkon meniča nad 10 kW)"),
    ("KGZ", 2, "Kogeneračný zdroj / KVET"),
    ("BAT", 2, "Batériové úložisko"),
    ("KTO", 2, "Katódová ochrana"),
    ("INE", 2, "Iná profesia vyššie neuvedená"),
];

/// A profession's code as annex 24 writes it: the old "MPL" is "MED".
pub fn profession_code(code: &str) -> &str {
    match code.trim() {
        "MPL" => "MED",
        c => c,
    }
}

/// The annex 24 profession `code` (or the old MPL): its code and name.
pub fn annex24(code: &str) -> Option<(&'static str, &'static str)> {
    let code = profession_code(code);
    ANNEX24_PROFESSIONS
        .iter()
        .find(|p| p.0 == code)
        .map(|p| (p.0, p.2))
}

/// "ASR – Architektonicko-stavebné riešenie", or the code as it is.
pub fn profession_name(code: &str) -> String {
    let code = profession_code(code);
    match PROFESSIONS.iter().find(|p| p.0 == code.trim()) {
        Some((c, n)) => format!("{c} – {n}"),
        None => code.trim().to_string(),
    }
}

/// The annexes of part E, as the construction portal lists their
/// folders, in its order (George 2026-12-05): a code of our own and the
/// portal's name. A project numbers those it has E.1, E.2… one after
/// another ([`annex_marks`]).
pub const ANNEXES: [(&str, &str); 18] = [
    ("PBS", "Požiarna bezpečnosť stavby"),
    ("POV", "Plán organizácie výstavby"),
    ("KSP", "Protokol z kontrolného statického posúdenia"),
    ("GEO", "Geodetické podklady"),
    ("PAM", "Pamiatkový výskum"),
    ("EIA", "Posúdenie vplyvov na životné prostredie"),
    ("EHB", "Energetické hodnotenie budovy"),
    ("DEN", "Dendrologické posúdenie"),
    ("NVD", "Náhradná výsadba drevín"),
    ("SVT", "Svetelno-technické posúdenie"),
    ("HGP", "Hydrogeologické posúdenie"),
    ("IGP", "Inžinierskogeologické posúdenie"),
    ("HLS", "Hluková štúdia"),
    ("ROZ", "Imisno-prenosové (rozptylová štúdia) posúdenie"),
    ("ECB", "Energetický certifikát budovy"),
    ("ENV", "Prieskum environmentálnej záťaže"),
    ("UOS", "Svetelno-technické riešenie umelého osvetlenia"),
    ("INE", "Iné posúdenie"),
];

/// The code annex 24 gives an annex of [`ANNEXES`] in its file's name
/// (`E00_HLU_001`): the portal's folders carry keys of our own, kept in
/// the projects as they are. The annex in force names the artificial
/// lighting STP, the same as the static check's protocol.
pub fn annex_file_code(key: &str) -> &str {
    match key {
        "KSP" | "UOS" => "STP",
        "GEO" => "GDP",
        "NVD" => "DEV",
        "SVT" => "SVP",
        "HLS" => "HLU",
        "ROZ" => "IPP",
        "ENV" => "PEZ",
        k => k,
    }
}

/// The annexes a project has when none are chosen: those the office
/// ticks for a house (George's portal, 2026-12-05).
pub const DEFAULT_ANNEXES: [&str; 2] = ["PBS", "EHB"];

/// The annexes of `info`, in the portal's order, each with its mark:
/// (code, name, "E.1").
pub fn annex_marks(info: &ProjectInfo) -> Vec<(&'static str, &'static str, String)> {
    let chosen: Vec<&str> = if info.annexes.is_empty() {
        DEFAULT_ANNEXES.to_vec()
    } else {
        info.annexes.iter().map(|s| s.as_str()).collect()
    };
    ANNEXES
        .iter()
        .filter(|a| chosen.contains(&a.0))
        .enumerate()
        .map(|(i, (code, name))| (*code, *name, format!("E.{}", i + 1)))
        .collect()
}

/// The mark of annex `code` in `info`'s documentation: "E.1".
pub fn annex_mark(info: &ProjectInfo, code: &str) -> Option<String> {
    annex_marks(info)
        .into_iter()
        .find(|a| a.0 == code)
        .map(|a| a.2)
}

/// One item of the project's notepad.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PadItem {
    pub text: String,
    /// A to-do (ticked or not); else a note.
    pub todo: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
    /// What it is about: an element or a view, selected or opened from it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<crate::ElementId>,
}

impl PadItem {
    /// Its first line.
    pub fn title(&self) -> &str {
        self.text.lines().next().unwrap_or("").trim()
    }
}

/// The old markdown notepad as items: `- [ ]` and `- [x]` lines are
/// to-dos, other lines join into notes, a blank line or heading ending one.
pub fn pad_from_markdown(md: &str) -> Vec<PadItem> {
    let mut out: Vec<PadItem> = vec![];
    let mut note: Option<PadItem> = None;
    let flush = |note: &mut Option<PadItem>, out: &mut Vec<PadItem>| {
        if let Some(n) = note.take().filter(|n| !n.text.trim().is_empty()) {
            out.push(n);
        }
    };
    for line in md.lines() {
        let t = line.trim();
        let todo = t.strip_prefix("- [ ] ").map(|r| (false, r)).or_else(|| {
            t.strip_prefix("- [x] ")
                .or(t.strip_prefix("- [X] "))
                .map(|r| (true, r))
        });
        if let Some((done, r)) = todo {
            flush(&mut note, &mut out);
            out.push(PadItem {
                text: r.into(),
                todo: true,
                done,
                link: None,
            });
        } else if t.is_empty() {
            flush(&mut note, &mut out);
        } else {
            let t = t.trim_start_matches('#').trim();
            match &mut note {
                Some(n) => {
                    n.text.push('\n');
                    n.text.push_str(t);
                }
                None => {
                    note = Some(PadItem {
                        text: t.into(),
                        ..Default::default()
                    })
                }
            }
        }
    }
    flush(&mut note, &mut out);
    out
}

/// Items as markdown: to-dos as `- [ ]`/`- [x]` lines, notes as
/// paragraphs, each link named after what it points at.
pub fn pad_to_markdown(
    items: &[&PadItem],
    name_of: &dyn Fn(crate::ElementId) -> Option<String>,
) -> String {
    let mut todos = String::new();
    let mut notes = String::new();
    for i in items {
        let link = i
            .link
            .and_then(name_of)
            .map(|n| format!(" (\u{2192} {n})"))
            .unwrap_or_default();
        if i.todo {
            let mut lines = i.text.lines();
            let first = lines.next().unwrap_or("");
            todos.push_str(&format!(
                "- [{}] {first}{link}\n",
                if i.done { "x" } else { " " }
            ));
            for l in lines {
                todos.push_str(&format!("  {l}\n"));
            }
        } else {
            notes.push_str(&format!("{}{link}\n\n", i.text.trim_end()));
        }
    }
    let mut out = String::new();
    if !todos.is_empty() {
        out.push_str("## To-dos\n\n");
        out.push_str(&todos);
        out.push('\n');
    }
    if !notes.is_empty() {
        out.push_str("## Notes\n\n");
        out.push_str(&notes);
    }
    out.trim_end().to_string() + "\n"
}

impl ProjectInfo {
    /// The meridian convergence in S-JTSK at the site, degrees: how far
    /// the geographic north turns clockwise from the grid's upright lines,
    /// `C = 18,626 − 0,75 · λ` (STN 73 4301:2021, B.1). Zero for a
    /// project not placed in S-JTSK: its north is typed by hand.
    pub fn convergence(&self) -> f64 {
        let Some([east, north]) = self.sjtsk else {
            return 0.0;
        };
        // the grid's middle meridian is 24°50' E, a degree of latitude
        // 111,2 km; the grid's zero lies at 59,75° N
        let lat = 59.75 + north / 111_200.0;
        let from_grid = 24.8333 + east / (111_320.0 * lat.to_radians().cos());
        let lon = match self.longitude {
            Some(l) if (l - from_grid).abs() < 0.5 => l,
            _ => from_grid,
        };
        18.626 - 0.75 * lon
    }

    /// How far the geographic north, the one the sun goes by, turns from
    /// the drawings' up, degrees anticlockwise: [`Self::true_north`] is
    /// the S-JTSK grid's north where the project is placed in S-JTSK.
    pub fn sun_north(&self) -> f64 {
        self.true_north - self.convergence()
    }

    /// Whether the sides' separation distances are the designer's typed
    /// ones rather than the fire safety calculation's.
    pub fn fire_distances_by_hand(&self) -> bool {
        match self.fire_distances_auto {
            Some(auto) => !auto,
            None => self.fire_distances.iter().any(|d| *d > 0.0),
        }
    }

    /// The revision as it is written: "00" until one is given.
    pub fn revision_or_first(&self) -> String {
        match self.revision.trim() {
            "" => "00".to_string(),
            r => r.to_string(),
        }
    }

    /// The title-block fields this fills, by the names title blocks use:
    /// only those with a value.
    pub fn fields(&self) -> Vec<(&'static str, String)> {
        [
            ("job", &self.name),
            ("project", &self.name),
            ("project_number", &self.number),
            ("client", &self.client),
            ("status", &self.status),
            ("issue_date", &self.issue_date),
            ("address", &self.address),
            ("site", &self.site_name),
            ("building", &self.building_name),
        ]
        .into_iter()
        .filter(|(_, v)| !v.trim().is_empty())
        .map(|(k, v)| (k, v.trim().to_string()))
        .collect()
    }

    /// Nothing filled in.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// The change that makes `info` the project's information: one undo
/// step, nothing when it is already so.
pub fn set_project(model: &crate::Model, info: ProjectInfo) -> crate::Transaction {
    let tx = crate::Transaction::new("Project information");
    match model.project_info() {
        Some((_, p)) if *p == info => tx,
        Some((id, _)) => {
            let Some(e) = model.get(id) else { return tx };
            let mut after = e.clone();
            after.kind = crate::ElementKind::Project(info);
            tx.replace(e.clone(), after)
        }
        None => tx.insert(crate::Element::new(
            "Project information",
            crate::ElementKind::Project(info),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_filled_fields_reach_the_title_blocks() {
        let p = ProjectInfo {
            name: "Maple Lane House".into(),
            client: "  ".into(),
            ..Default::default()
        };
        let f = p.fields();
        assert!(f.contains(&("job", "Maple Lane House".to_string())));
        assert!(f.contains(&("project", "Maple Lane House".to_string())));
        assert!(!f.iter().any(|(k, _)| *k == "client"));
        assert!(ProjectInfo::default().is_empty());
    }

    #[test]
    fn the_old_notepad_reads_as_items_and_writes_back_as_markdown() {
        let md = "- [x] Start a new project\n- [ ] testing a new note\n\nA note\nits second line";
        let items = pad_from_markdown(md);
        assert_eq!(items.len(), 3);
        assert!(items[0].todo && items[0].done);
        assert_eq!(items[2].title(), "A note");
        let refs: Vec<&PadItem> = items.iter().collect();
        let back = pad_to_markdown(&refs, &|_| None);
        assert!(back.contains("- [x] Start a new project"));
        assert!(back.contains("## Notes"));
        assert_eq!(
            pad_from_markdown(&back).iter().filter(|i| i.todo).count(),
            2
        );
    }

    #[test]
    fn setting_it_twice_keeps_one_element() {
        let mut doc = crate::document::Document::new();
        let a = ProjectInfo {
            name: "A".into(),
            ..Default::default()
        };
        doc.commit(set_project(doc.model(), a.clone())).unwrap();
        let b = ProjectInfo {
            name: "B".into(),
            ..a.clone()
        };
        doc.commit(set_project(doc.model(), b)).unwrap();
        let n = doc
            .model()
            .iter()
            .filter(|e| matches!(e.kind, crate::ElementKind::Project(_)))
            .count();
        assert_eq!(n, 1);
        assert_eq!(doc.model().project_info().unwrap().1.name, "B");
        assert!(
            set_project(doc.model(), doc.model().project_info().unwrap().1.clone())
                .ops
                .is_empty()
        );
    }
}

/// Every site plan turned `degrees` further anticlockwise on screen and
/// paper (project north against true north, as Revit has it): the model
/// stays as it was drawn, so the floor plans keep their way up (George:
/// turning north turned his building in the 1st floor plan).
pub fn turn_site_plans(model: &crate::Model, degrees: f64) -> crate::Transaction {
    let mut tx = crate::Transaction::new("Rotate project north");
    for e in model.iter() {
        let crate::ElementKind::View(v) = &e.kind else {
            continue;
        };
        if !v.graphics.range.is_site() || !matches!(v.kind, crate::ViewKind::Plan { .. }) {
            continue;
        }
        let t = (v.turn + degrees + 180.0).rem_euclid(360.0) - 180.0;
        let t = (t * 1e9).round() / 1e9;
        let mut now = e.clone();
        if let crate::ElementKind::View(w) = &mut now.kind {
            w.turn = if t.abs() < 1e-9 { 0.0 } else { t };
        }
        if now != *e {
            tx = tx.replace(e.clone(), now);
        }
    }
    tx
}

/// The project's north turned by `degrees` anticlockwise (PilonDesigner's
/// "Otočiť projektový sever"): the whole model, the building and what is
/// round it (terrain, parcels, map underlays), turns about the origin, so
/// that the plans draw turned; true north stays where it is on the ground
/// ([`ProjectInfo::true_north`] turns with the model), the origin stays
/// on its S-JTSK point and every height stays as it is.
pub fn rotate_north(model: &crate::Model, degrees: f64) -> crate::Transaction {
    use crate::{ElementKind, ViewKind};
    let turn = crate::transform::Xform::Rotate {
        center: glam::DVec2::ZERO,
        degrees,
    };
    let rot = glam::DVec2::from_angle(degrees.to_radians());
    let in_plan = |view: crate::ElementId| {
        matches!(
            model.get(view).map(|e| &e.kind),
            Some(ElementKind::View(v)) if matches!(v.kind, ViewKind::Plan { .. })
        )
    };
    let mut tx = crate::Transaction::new("Rotate project north");
    let mut has_project = false;
    for e in model.iter() {
        let mut now = e.clone();
        match &mut now.kind {
            // these go with what they are in, or lie on paper
            ElementKind::Opening(_)
            | ElementKind::Valve(_)
            | ElementKind::Circuit(_)
            | ElementKind::Level(_)
            | ElementKind::PaperMark(_) => continue,
            ElementKind::Project(p) => {
                has_project = true;
                let n = (p.true_north + degrees + 180.0).rem_euclid(360.0) - 180.0;
                p.true_north = (n * 1e6).round() / 1e6;
            }
            // what is written in a plan turns with the plan
            ElementKind::Tag(t) if in_plan(t.view) => {
                t.offset = rot.rotate(t.offset);
                t.elbow = t.elbow.map(|p| rot.rotate(p));
                t.end = t.end.map(|p| rot.rotate(p));
            }
            ElementKind::Note(n) if in_plan(n.view) => {
                n.at = rot.rotate(n.at);
                n.elbow = n.elbow.map(|p| rot.rotate(p));
                n.leader = n.leader.map(|mut p| {
                    if p.host.is_none() {
                        p.local = rot.rotate(p.local);
                    }
                    p
                });
            }
            ElementKind::Dimension(d) if in_plan(d.view) => {
                // across and up the drawing swap on a quarter turn; at
                // any other angle the dimension follows what it measures
                use crate::annotation::DimAxis;
                let quarters = (degrees / 90.0).round();
                let square = (degrees - quarters * 90.0).abs() < 1e-6;
                d.axis = match (d.axis, square, quarters.rem_euclid(2.0) == 1.0) {
                    (DimAxis::Aligned, ..) => DimAxis::Aligned,
                    (a, true, false) => a,
                    (DimAxis::Horizontal, true, true) => DimAxis::Vertical,
                    (DimAxis::Vertical, true, true) => DimAxis::Horizontal,
                    (_, false, _) => DimAxis::Aligned,
                };
                for p in d.points_mut() {
                    if p.host.is_none() {
                        p.local = rot.rotate(p.local);
                    }
                }
                if let Some(c) = &mut d.center {
                    if c.host.is_none() {
                        c.local = rot.rotate(c.local);
                    }
                }
            }
            _ => match crate::transform::transformed(model, e, &turn) {
                Some(n) => now = n,
                None => continue,
            },
        }
        if now != *e {
            tx = tx.replace(e.clone(), now);
        }
    }
    if !has_project {
        tx = tx.insert(crate::Element::new(
            "Project",
            ElementKind::Project(ProjectInfo {
                true_north: degrees,
                ..Default::default()
            }),
        ));
    }
    tx
}

#[cfg(test)]
mod north_tests {
    use crate::{Document, ElementKind};

    /// A map's parcel boundary (a line of a DXF reference) picked: the
    /// map turns with the model, so the boundary ends up level.
    #[test]
    fn a_reference_line_turned_level_turns_the_map_with_it() {
        use crate::{Element, RefSource, Reference, View};
        use glam::DVec2;
        let mut doc = Document::from_model(crate::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let view = Element::new("Situácia", ElementKind::View(View::plan(level)));
        let vid = view.id;
        let mut r = Reference::new(
            RefSource::Dxf {
                path: "situacia.dxf".into(),
                unit: Some(1.0),
            },
            vec![vid],
        );
        r.in_place([DVec2::new(-10.0, -10.0), DVec2::new(30.0, 30.0)]);
        r.at += DVec2::new(5.0, 3.0);
        let e = Element::new("Map", ElementKind::Reference(r));
        let rid = e.id;
        doc.commit(crate::Transaction::new("Map").insert(view).insert(e))
            .unwrap();
        let line = |doc: &Document| {
            let ElementKind::Reference(r) = &doc.model().get(rid).unwrap().kind else {
                panic!()
            };
            (
                r.place(DVec2::new(0.0, 0.0)),
                r.place(DVec2::new(10.0, 3.0)),
            )
        };
        let (a, b) = line(&doc);
        let th = (b - a).to_angle().to_degrees();
        let by = (th / 90.0).round() * 90.0 - th;
        doc.commit(super::rotate_north(doc.model(), by)).unwrap();
        let (a, b) = line(&doc);
        assert!((a.y - b.y).abs() < 1e-9, "{a} {b}");
    }

    #[test]
    fn the_project_turns_and_true_north_stays_on_the_ground() {
        let mut doc = Document::from_model(crate::sample::sample_house());
        let walls = |doc: &Document| -> Vec<(glam::DVec2, glam::DVec2, f64)> {
            doc.model()
                .iter()
                .filter_map(|e| match &e.kind {
                    ElementKind::Wall(w) => Some((w.start, w.end, w.height)),
                    _ => None,
                })
                .collect()
        };
        let before = walls(&doc);
        let north = doc
            .model()
            .project_info()
            .map_or(0.0, |(_, p)| p.true_north);
        doc.commit(super::rotate_north(doc.model(), 30.0)).unwrap();
        let rot = glam::DVec2::from_angle(30f64.to_radians());
        for (b, a) in before.iter().zip(walls(&doc)) {
            assert!((rot.rotate(b.0) - a.0).length() < 1e-9);
            assert!((rot.rotate(b.1) - a.1).length() < 1e-9);
            assert_eq!(b.2, a.2, "heights stay");
        }
        let now = doc.model().project_info().unwrap().1.true_north;
        assert!((now - north - 30.0).abs() < 1e-9);
        // and back
        doc.commit(super::rotate_north(doc.model(), -30.0)).unwrap();
        for (b, a) in before.iter().zip(walls(&doc)) {
            assert!((b.0 - a.0).length() < 1e-9 && (b.1 - a.1).length() < 1e-9);
        }
    }
}

#[cfg(test)]
mod stage_tests {
    use super::*;

    #[test]
    fn a_stage_has_its_code_and_other_text_none() {
        assert_eq!(stage_code("Projekt stavby"), Some("PSP"));
        assert_eq!(stage_code(" Vykonávací projekt "), Some("VPP"));
        assert_eq!(stage_code("Planning application"), None);
        assert_eq!(stage_code("Zmena projektu stavby"), Some("PSZ"));
    }

    #[test]
    fn a_kind_of_building_is_checked_against_the_decree() {
        for (code, name) in BUILDING_KINDS {
            assert_eq!(kind_fault(&format!("{code} – {name}")), None, "{code}");
        }
        assert_eq!(kind_fault(""), None);
        assert_eq!(kind_fault("1111"), None);
        assert_eq!(
            kind_fault("1511 – Drobné stavby prízemné"),
            Some(KindFault::Retired("3511"))
        );
        // the same number, another thing
        assert_eq!(
            kind_fault("2321 – Prípojky plynu"),
            Some(KindFault::Retired("3111"))
        );
        assert_eq!(kind_fault("2321 – Stavby energetických zdrojov"), None);
        assert_eq!(kind_fault("1263 – Školy"), Some(KindFault::Unknown));
        assert_eq!(kind_fault("rodinný dom"), Some(KindFault::Unknown));
        // every code named as the present one is in the decree
        for (old, now) in RETIRED_KINDS {
            assert!(!BUILDING_KINDS.iter().any(|k| k.0 == old), "{old}");
            for n in now.split(", ") {
                assert!(BUILDING_KINDS.iter().any(|k| k.0 == n), "{n}");
            }
        }
    }

    #[test]
    fn an_annex_has_its_code_of_annex_24() {
        let codes: Vec<&str> = ANNEXES.iter().map(|a| annex_file_code(a.0)).collect();
        assert_eq!(
            codes,
            [
                "PBS", "POV", "STP", "GDP", "PAM", "EIA", "EHB", "DEN", "DEV", "SVP", "HGP", "IGP",
                "HLU", "IPP", "ECB", "PEZ", "STP", "INE"
            ]
        );
    }
}

/// How the fire barriers of an ETICS of combustible insulation are made
/// (Weber ETICS manual s. 16-17, after STN 73 0802): bands of mineral
/// wool in the insulation layer of outer walls, at the plinth and about
/// the floors, as the building's fire height asks.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EticsBarriers {
    /// No barriers made (the designer draws them some other way).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// The top of the plinth barrier over the ground, m (most 0.6).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plinth_top: Option<f64>,
    /// A barrier's height, m (0.2; 0.15 to 0.4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// Their material; none takes the base's façade mineral wool.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<crate::ElementId>,
    /// A barrier at every floor, not only the first (up to 7 m) the
    /// table asks of buildings up to 12 m.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub every_floor: bool,
    /// Bands over the openings of each storey, 500 mm past their sides,
    /// instead of round the building about the floors.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub over_openings: bool,
    /// No parapet band at the top of the walls under a roof that burns.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_parapet: bool,
}

impl EticsBarriers {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn plinth_top(&self) -> f64 {
        self.plinth_top.unwrap_or(0.6)
    }
    pub fn width(&self) -> f64 {
        self.width.unwrap_or(0.2)
    }
}

#[cfg(test)]
mod convergence_tests {
    use super::ProjectInfo;

    #[test]
    fn the_suns_north_turns_clockwise_from_the_sjtsk_grid() {
        let mut p = ProjectInfo {
            true_north: 10.0,
            ..ProjectInfo::default()
        };
        assert_eq!(p.sun_north(), 10.0, "typed by hand, no S-JTSK");
        // Bratislava, 17,11° E: 5,8°; Košice, 21,26° E: 2,7°
        p.sjtsk = Some([-573_000.0, -1_280_000.0]);
        assert!((p.convergence() - 5.8).abs() < 0.1, "{}", p.convergence());
        assert!((p.sun_north() - 4.2).abs() < 0.1);
        p.longitude = Some(17.1077);
        assert!((p.convergence() - 5.795).abs() < 0.001);
        p.longitude = None;
        p.sjtsk = Some([-262_000.0, -1_239_000.0]);
        assert!((p.convergence() - 2.7).abs() < 0.15, "{}", p.convergence());
    }
}
