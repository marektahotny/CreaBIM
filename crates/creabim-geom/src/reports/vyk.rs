//! D.4 Vykurovanie, the technical report, as the office's UK-Sprava.odt:
//! the heat loss, the heat source, the heating system (underfloor
//! heating and radiators), hot water, control, the pipes' material, what
//! the other professions provide, the tests. The wording is the sample's;
//! the figures are the written heat loss, underfloor heating, heating
//! and expansion vessel calculations', the products the model's.

use super::docx::{Block, Doc, Look, Run};
use super::tzb::{self, and_list};
use super::{fill, n, thousands, Ctx};
use creabim_core::catalogue::heat;

fn p(t: impl Into<String>) -> Block {
    super::docx::para(t)
}

/// The heat loss paragraphs.
pub fn heat_need(cx: &Ctx) -> Vec<Block> {
    let mut out = vec![];
    match tzb::heat_loss(cx.model) {
        Some(h) => {
            let site = if cx.info.climate_site.trim().is_empty() {
                String::new()
            } else {
                format!(" v lokalite {}", cx.info.climate_site.trim())
            };
            let season = match (h.days, h.te_heating) {
                (Some(d), Some(t)) => format!(
                    " Vykurovacie obdobie trvá {} dní s priemernou vonkajšou teplotou {} °C.",
                    n(d, 0),
                    n(t, 1)
                ),
                _ => String::new(),
            };
            out.push(p(format!(
                "Objekt bude osadený{site} s vonkajšou výpočtovou teplotou θe = {} °C.{season} \
                 Tepelné straty boli vypočítané podľa STN EN 12831-1:2019{}.",
                n(h.te, 0),
                if h.detailed {
                    " podrobnou metódou"
                } else {
                    ""
                }
            )));
            out.push(Block::Para(vec![
                Run::plain("Tepelné straty prestupom a vetraním predstavujú pre riešený objekt "),
                Run::bold(format!("{} W", thousands(h.phi_w))),
                Run::plain(if h.area_m2 > 0.0 {
                    format!(" (vykurovaná plocha {} m²).", n(h.area_m2, 2))
                } else {
                    ".".into()
                }),
            ]));
            if !h.temps.is_empty() {
                out.push(p("Navrhované vnútorné výpočtové teploty v jednotlivých miestnostiach podľa STN EN 12831-1:"));
                out.push(Block::Bullets(
                    h.temps
                        .iter()
                        .map(|(t, names)| {
                            vec![Run::plain(format!(
                                "{} θint = {} °C",
                                names.join(", "),
                                n(*t, 0)
                            ))]
                        })
                        .collect(),
                ));
            }
        }
        None => out.push(p(fill(
            "tepelné straty – spustiť výpočet tepelných strát a zapísať výsledky do modelu",
        ))),
    }
    out
}

/// The heat source: the heat pump's units, where they stand, the
/// expansion vessel.
pub fn source(cx: &Ctx) -> Vec<Block> {
    let m = cx.model;
    let units = tzb::heat_units(m);
    let mut out = vec![];
    if units.is_empty() {
        out.push(p(fill(
            "zdroj tepla – v modeli nie je umiestnený zdroj tepla",
        )));
        return out;
    }
    let mut text = String::new();
    let outdoor: Vec<_> = units
        .iter()
        .filter(|u| heat::is_hp_outdoor(u.0.kind))
        .collect();
    let indoor: Vec<_> = units
        .iter()
        .filter(|u| !heat::is_hp_outdoor(u.0.kind))
        .collect();
    let param = |u: &heat::HeatUnit, key: &str| {
        u.params
            .iter()
            .find(|(k, _)| k.starts_with(key))
            .map(|(_, v)| v.clone())
    };
    // the kind and its parameters, no maker (George 2026-12-16)
    if let Some((u, _, _)) = outdoor.first() {
        let out_kw = param(u, "Tepelný výkon A-7/W35")
            .map(|v| format!(" s tepelným výkonom {v} pri A-7/W35"))
            .unwrap_or_default();
        let what = if indoor
            .iter()
            .any(|(i, ..)| heat::tank_litres(i.kind).is_some())
        {
            "Na vykurovanie a prípravu TV"
        } else {
            "Na vykurovanie"
        };
        text += &format!(
            "{what} bolo navrhnuté tepelné čerpadlo vzduch–voda v delenom vyhotovení (split) – \
             vonkajšia jednotka{out_kw}"
        );
        if let Some((iu, ..)) = indoor.first() {
            text += &format!(", a {}", iu.kind.neutral());
        }
        text += ".";
        if let Some(r) = param(u, "Chladivo") {
            text += &format!(" Chladivo {r}.");
        }
    } else if let Some((u, _, _)) = indoor.first() {
        text += &format!("Ako zdroj tepla je navrhnutý {}.", u.kind.neutral());
    }
    if let Some((u, _, _)) = indoor.first() {
        if let Some(l) = heat::tank_litres(u.kind) {
            text += &format!(
                " Zdroj tepla bude zabezpečovať teplo pre vykurovanie objektu a prípravu TV \
                 integrovaným zásobníkovým ohrievačom s objemom {} l.",
                n(l, 0)
            );
        }
        if let Some(b) = param(u, "Elektrický dohrev") {
            text += &format!(" Zdroj je vybavený elektrickým dohrevom: {b}.");
        }
    }
    match tzb::system_text(m, "expvessel", "UK", "vn") {
        Some(vn) => {
            let own = indoor
                .first()
                .and_then(|(u, ..)| param(u, "Expanzná nádoba"));
            text += &format!(
                " Sústava bude vybavená tlakovou expanznou nádobou s membránou, potrebný objem \
                 podľa STN EN 12828+A1 je {}, navrhnuté nádoby spolu {vn}{}.",
                tzb::system_text(m, "expvessel", "UK", "vn_min").unwrap_or_default(),
                own.map(|o| format!(" (v jednotke {o})"))
                    .unwrap_or_default()
            );
        }
        None => {
            text += &format!(
                " {}",
                fill("expanzná nádoba – spustiť výpočet expanznej nádoby a zapísať výsledky")
            )
        }
    }
    let where_in = indoor
        .first()
        .and_then(|(_, _, o)| tzb::room_of(m, o))
        .map(|r| {
            format!(
                " Vnútorná jednotka bude osadená v miestnosti {}.",
                r.to_lowercase()
            )
        })
        .unwrap_or_default();
    let where_out = if outdoor.is_empty() {
        String::new()
    } else {
        " Vonkajšia jednotka bude osadená za obvodovým múrom v exteriéri.".into()
    };
    text += &where_in;
    text += &where_out;
    out.extend(cx.blocks("vyk.zdroj", "Zdroj tepla", text));
    out
}

/// The heating system: underfloor heating, radiators, pipes.
pub fn system(cx: &Ctx) -> Vec<Block> {
    let m = cx.model;
    let mut out = vec![];
    let fh = tzb::floor_heat(m);
    let rads = tzb::radiators(m);
    let kind = match (&fh, rads.is_empty()) {
        (Some(_), false) => "kombinácia podlahového sálavého vykurovania s vykurovacími telesami",
        (Some(_), true) => "podlahové sálavé vykurovanie",
        (None, false) => "teplovodné vykurovanie vykurovacími telesami",
        (None, true) => "",
    };
    if kind.is_empty() {
        out.push(p(fill(
            "vykurovacia sústava – v modeli nie je podlahové vykurovanie ani vykurovacie telesá",
        )));
        return out;
    }
    out.push(p(format!(
        "Navrhnutá bola {kind}. Sústava je navrhnutá so spodným rozvodom vedeným v podlahe (vo \
         vrstve tepelnej izolácie)."
    )));
    if let Some(f) = &fh {
        let pipes = tzb::pipes(m, "UKP")
            .into_iter()
            .filter(|(_, p)| p.pipe_type == "HERZFH" || p.pipe_type == "WFHE")
            .collect::<Vec<_>>();
        let pipe = if pipes.is_empty() {
            fill("rúrky podlahového vykurovania")
        } else {
            format!(
                "{} – {}",
                tzb::sizes(&pipes).join(", "),
                and_list(&tzb::type_names(&pipes))
            )
        };
        let boards = tzb::ufh_boards(m);
        let board = if boards.is_empty() {
            fill("systémová doska")
        } else {
            and_list(&boards)
        };
        let spacing = f
            .spacings_mm
            .iter()
            .map(|s| n(*s, 0))
            .collect::<Vec<_>>()
            .join(", ");
        let manifolds = tzb::manifolds(m);
        let mixing = if f.mixing {
            ", ten bude zabezpečený zmiešavacím ventilom v zmysle výkresovej dokumentácie"
        } else {
            ""
        };
        let mut t = format!(
            "Podlahové vykurovanie je navrhnuté na teplotný spád {}/{} °C{mixing}. Vykurovaciu \
             plochu tvoria vykurovacie rúrky {pipe} zabetónované v konštrukcii podlahy, uložené \
             na systémovej doske – {board}. Rozteč rúrok je {spacing} mm. Vykurovanie je \
             navrhnuté tak, že najdlhší vykurovací okruh má {} m rúrok. Pri všetkých prechodoch \
             podlahovej rúrky cez dilatačnú škáru alebo stenu, pod dverami, ako aj pri napojení \
             rúrky na teleso rozdeľovača, sa rúrka opatrí v mieste prechodu ochrannou rúrkou \
             min. 40 cm. Všade treba dôsledne dodržať dilatačné celky podlahy. Naznačené \
             dilatácie pri podlahovom vykurovaní je potrebné dodržať aj v nášľapnej vrstve \
             podlahy. Nášľapné vrstvy musia mať atest o vhodnosti použitia pre podlahové \
             vykurovanie (prípadnú zmenu nášľapnej vrstvy podlahy je nutné konzultovať s \
             projektantom ÚK).",
            n(f.supply_c, 0),
            n(f.return_c, 0),
            n(f.longest_loop_m, 1),
        );
        t += &format!(
            " Výkon podlahového vykurovania je {} kW v {} okruhoch",
            n(f.power_kw, 2),
            f.loops
        );
        // the manifolds by their circuits, no maker (George 2026-12-16)
        t += &if manifolds.is_empty() {
            ".".to_string()
        } else {
            let known: Vec<String> = manifolds.iter().flatten().map(|n| n.to_string()).collect();
            let circuits = if known.len() == manifolds.len() {
                format!(" s {} okruhmi", and_list(&known))
            } else {
                String::new()
            };
            if manifolds.len() == 1 {
                format!(", ktoré sú vyvedené z rozdeľovača podlahového vykurovania{circuits}.")
            } else {
                format!(
                    ", ktoré sú vyvedené z {} rozdeľovačov podlahového vykurovania{circuits}.",
                    manifolds.len()
                )
            }
        };
        if !f.short.is_empty() {
            t += &format!(
                " {}",
                fill(&format!(
                    "podlahové vykurovanie nepokryje tepelnú stratu miestností {} – doplnkové vykurovanie",
                    f.short.join(", ")
                ))
            );
        }
        out.extend(cx.blocks("vyk.podlahove", "Podlahové vykurovanie", t));
    }
    if !rads.is_empty() {
        let temps = fh
            .as_ref()
            .and_then(|f| f.radiator_supply_c.zip(f.radiator_return_c))
            .map(|(s, r)| format!(" na teplotný spád {}/{} °C", n(s, 0), n(r, 0)))
            .unwrap_or_default();
        out.extend(cx.blocks(
            "vyk.telesa",
            "Vykurovacie telesá",
            format!(
                "Vykurovacie telesá{temps}: {}.",
                and_list(&tzb::counted(rads))
            ),
        ));
    }
    out
}

pub fn doc(cx: &Ctx) -> Doc {
    let m = cx.model;
    let mut blocks = cx.classic_head("VYKUROVANIE");
    blocks.push(Block::Para(vec![
        Run::plain(format!(
            "{} rieši teplovodné vykurovanie objektu ",
            capital(&format!(
                "projekt pre {}",
                super::zti::stage_words(&cx.info.status)
            ))
        )),
        Run::bold(cx.quoted_object()),
        Run::plain("."),
    ]));
    blocks.push(Block::Sub("Potreba tepla :".into()));
    blocks.extend(heat_need(cx));
    blocks.push(Block::Sub("Zdroj tepla :".into()));
    blocks.extend(source(cx));
    blocks.push(Block::Sub("Vykurovacia sústava :".into()));
    blocks.extend(system(cx));
    let units = tzb::heat_units(m);
    if let Some(l) = units.iter().find_map(|(u, ..)| heat::tank_litres(u.kind)) {
        blocks.push(Block::Sub("Príprava TV :".into()));
        blocks.extend(cx.blocks(
            "vyk.tv",
            "Príprava TV",
            format!(
                "Príprava TV je zabezpečená integrovaným zásobníkom TV s objemom {} l. Primárnym \
                 zdrojom tepla pre prípravu TV je tepelné čerpadlo. Tá bude zabezpečovaná cez \
                 trojcestný elektromotorický prepínací ventil, ktorý bude ovládaný automatikou \
                 zdroja tepla. Pripojenie na domový rozvod TV a SV rieši projekt zdravotechniky.",
                n(l, 0)
            ),
        ));
    }
    blocks.push(Block::Sub("Regulácia vykurovacej sústavy :".into()));
    let rooms = match tzb::floor_heat(m) {
        Some(f) if f.regulation => {
            " Okrem toho budú regulované aj jednotlivé miestnosti: priestorovým termostatom v \
             každej miestnosti a termoelektrickým pohonom na každom okruhu rozdeľovača, \
             zapojenými cez svorkovnicu."
                .to_string()
        }
        _ => format!(" {}", fill("regulácia jednotlivých miestností")),
    };
    blocks.extend(cx.blocks(
        "vyk.regulacia",
        "Regulácia vykurovacej sústavy",
        format!(
            "Regulácia teploty vykurovania bude ekvitermická podľa vonkajšej teploty, s \
             ovládacím zariadením umiestneným v referenčnej miestnosti a pripojeným na \
             automatiku zdroja tepla. Teplota vykurovacej vody bude regulovaná v závislosti od \
             teploty vonkajšieho vzduchu. Regulácia bude vybavená snímačom vonkajšej teploty, \
             snímačom teploty vykurovacej vody a snímačom teploty TV v zásobníku.\n\nSnímač \
             vonkajšej teploty je potrebné namontovať na severnú alebo severozápadnú, zatienenú \
             fasádu objektu vo výške min. 3,0 m nad terénom. Snímač nesmie byť ovplyvňovaný \
             teplom unikajúcim z okien, dverí či vetracích otvorov v obvodovom plášti budovy.{rooms}"
        ),
    ));
    blocks.push(Block::Sub("Materiál rozvodov vykurovacej sústavy :".into()));
    let mut ukp = tzb::pipes(m, "UKP");
    ukp.extend(tzb::pipes(m, "UKS"));
    let mains: Vec<_> = ukp
        .iter()
        .copied()
        .filter(|(_, p)| p.pipe_type != "HERZFH" && p.pipe_type != "WFHE")
        .collect();
    let material = if ukp.is_empty() {
        fill("rozvody ÚK – v modeli nie sú nakreslené")
    } else {
        let insul = match tzb::floor_heat(m).map(|f| f.insulation) {
            Some(k) if !k.is_empty() => format!(" {k}"),
            Some(_) => String::new(),
            None => format!(" {}", fill("materiál izolácie")),
        };
        let thick = tzb::insulations(&mains)
            .iter()
            .map(|t| format!("{} mm", n(*t, 0)))
            .collect::<Vec<_>>()
            .join(" / ");
        format!(
            "Celá vykurovacia sústava bude vyhotovená z rúr {} predpísanej dimenzie ({}) \
             spájaných lisovanými tvarovkami. Rozvody od zdroja tepla k rozdeľovačom a k \
             vykurovacím telesám budú izolované tepelnou izoláciou{insul}{}.",
            and_list(&tzb::type_names(&ukp)),
            tzb::sizes(&mains).join(", "),
            if thick.is_empty() {
                String::new()
            } else {
                format!(" hr. {thick}")
            }
        )
    };
    blocks.extend(cx.blocks("vyk.material", "Materiál rozvodov", material));
    if let Some(pump) = tzb::system_num(m, "heating", "UKP", "pump") {
        blocks.push(p(format!(
            "Potrebný dopravný tlak obehového čerpadla je {} kPa pri prietoku {} l/s.",
            n(pump, 1),
            tzb::system_num(m, "heating", "UKP", "flow")
                .map(|q| n(q, 3))
                .unwrap_or_else(|| fill("prietok"))
        )));
    }
    blocks.push(Block::Sub("Požiadavky pre iné profesie :".into()));
    let supply = units
        .iter()
        .find(|(u, ..)| heat::is_hp_outdoor(u.kind))
        .or(units.first())
        .and_then(|(_, e, _)| creabim_core::objects::type_of(m, e))
        .and_then(|t| t.supply);
    let power = match supply {
        Some(s) => format!(
            "prívod {} V so samostatným istením pre tepelné čerpadlo{}",
            if s.three_phase { 400 } else { 230 },
            s.power_w
                .map(|w| format!(" (príkon {} kW)", n(w / 1000.0, 2)))
                .unwrap_or_default()
        ),
        // the units' own data sheets: their supply and the electric
        // backup heater, where the maker gives its power
        None => {
            let param = |u: &heat::HeatUnit, key: &str| {
                u.params
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| v.clone())
            };
            let mut parts = vec![];
            for (u, ..) in &units {
                let Some(v) = param(u, "Napájanie") else {
                    continue;
                };
                let what = if heat::is_hp_outdoor(u.kind) {
                    "vonkajšiu jednotku tepelného čerpadla"
                } else if u.kind.is_heat_pump() {
                    "vnútornú jednotku tepelného čerpadla"
                } else {
                    "zdroj tepla"
                };
                let backup = param(u, "Elektrický dohrev")
                    .filter(|b| b.starts_with(|c: char| c.is_ascii_digit()))
                    .map(|b| format!(", elektrický dohrev {b}"))
                    .unwrap_or_default();
                parts.push(format!("{what} ({v}{backup})"));
            }
            if parts.is_empty() {
                fill("prívod pre zdroj tepla")
            } else {
                format!("prívod so samostatným istením pre {}", and_list(&parts))
            }
        }
    };
    let tv = tzb::largest(&tzb::pipes(m, "TV")).unwrap_or_else(|| fill("dimenzia"));
    blocks.extend(cx.blocks(
        "vyk.profesie",
        "Požiadavky pre iné profesie",
        format!(
            "Elektro zabezpečí {power}. Zdravotechnika zabezpečí pripojenie zásobníka TV na \
             domový rozvod SV a TV {tv}."
        ),
    ));
    // HERZ "Hydraulická tlaková skúška pre rozvody vykurovania podľa STN
    // EN 14336" (George 2026-12-05, creabim/sprava-vzory/): 1,3 × the
    // highest working pressure, at least 1 bar; 2 h, topped up, 12 h, a
    // drop of 0,2 bar at most; the highest working pressure is the
    // safety valve's of the expansion vessel calculation
    let test = match tzb::setting_num(m, "expvessel", "p_sv") {
        Some(p) => format!(
            "max. prevádzkový tlak sústavy {} bar (otvárací pretlak poistného ventilu) × 1,3 = {} bar",
            n(p, 1),
            n((1.3 * p).max(1.0), 1)
        ),
        None => fill("max. prevádzkový tlak – výpočet expanznej nádoby"),
    };
    blocks.extend(cx.blocks(
        "vyk.skusky",
        "Skúšky",
        format!(
            "Po ukončení montážnych prác sa na dokončenom a nezakrytom systéme vykoná hydraulická \
             tlaková skúška vodou v zmysle STN EN 14336 podľa postupu výrobcu rúrok. Pred \
             skúškou sa zo systému demontujú meracie a bezpečnostné zariadenia (merače tepla, \
             tlakové expanzné nádoby, tlakové spínače), uzatvoria sa ventily na koncoch skúšaného \
             systému a otvoria všetky ventily v ňom; systém sa napustí vodou a riadne odvzdušní.\n\n\
             - skúšobný tlak: {test} (najmenej 1 bar); všetky komponenty musia byť navrhnuté na \
             tento tlak,\n\
             - po 2 hodinách sa tlak skontroluje a pri poklese (dilatácia rúrok) sa dotlakuje na \
             skúšobný tlak,\n\
             - skúšobný tlak pôsobí ďalších 12 hodín, počas ktorých sa vizuálne kontroluje celý \
             systém, hlavne všetky spoje,\n\
             - systém vyhovuje, ak tlak po 12 hodinách neklesne o viac ako 0,2 bar; inak sa \
             netesnosti odstránia a skúška sa opakuje.\n\n\
             O skúške sa vyhotoví protokol. Po tlakovej skúške sa vykoná vykurovacia skúška, \
             počas ktorej bude doregulovaný vykurovací systém nastavením regulačných armatúr \
             vykurovacích telies a rozdeľovačov podlahového vykurovania."
        ),
    ));
    blocks.push(Block::Signature {
        place_date: cx.place_date(),
        name: super::surname_caps(&cx.signer(Some("VYK"))),
    });
    Doc {
        look: Look::Classic,
        header: cx.classic_header(),
        blocks,
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}
