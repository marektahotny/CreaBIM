//! D.3 Zdravotechnická inštalácia, the technical report, as the
//! office's ZTI-Sprava.odt: the sewer (service connection, the foul
//! drainage inside, rain water) and the water supply (service pipe and
//! the water demand by vyhl. 684/2006, the water inside), its wording
//! the sample's, its pipes, sizes, products and figures the model's.
//! The same paragraphs stand in the summary report's chapter 7.

use super::docx::{Block, Doc, Look, Run};
use super::tzb::{self, and_list};
use super::{fill, n, Ctx};

fn p(t: impl Into<String>) -> Block {
    super::docx::para(t)
}

/// The sewer: the service connection, the drainage inside, the waste
/// water's year. `numbered`: the classic report's "1.1" headings.
pub fn sewer(cx: &Ctx, numbered: bool) -> Vec<Block> {
    let m = cx.model;
    let all = tzb::pipes(m, "K");
    let ground: Vec<_> = all
        .iter()
        .copied()
        .filter(|(_, p)| tzb::in_ground(p))
        .collect();
    let inside: Vec<_> = all
        .iter()
        .copied()
        .filter(|(_, p)| !tzb::in_ground(p))
        .collect();
    let stacks: Vec<_> = inside
        .iter()
        .copied()
        .filter(|(_, p)| p.is_vertical())
        .collect();
    let mut out = vec![];
    let sub = |t: &str| {
        if numbered {
            Block::Sub(t.to_string())
        } else {
            Block::Minor(
                t.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ')
                    .trim_end_matches(':')
                    .to_string(),
            )
        }
    };
    out.push(sub("1.1 Kanalizačná prípojka:"));
    let chamber = tzb::site_objects(m, "site-")
        .into_iter()
        .filter(|(e, _)| {
            let l = e.name.to_lowercase();
            (l.contains("chamber") || l.contains("revízn") || l.contains("inspection"))
                && !l.contains("water meter")
        })
        .map(|(e, _)| tzb::object_name(e))
        .next();
    let connection = if ground.is_empty() {
        fill("kanalizačná prípojka – v modeli nie je nakreslené potrubie kanalizácie v zemi")
    } else {
        let dn = tzb::largest(&ground).unwrap_or_default();
        let fall = tzb::least_fall(&ground)
            .map(|f| format!(" so sklonom min. {} %", n(f, 1)))
            .unwrap_or_default();
        let chamber = match &chamber {
            Some(c) => format!(
                ", cez revíznu šachtu R.Š. ({c}), ktorá sa bude nachádzať na pozemku investora"
            ),
            None => String::new(),
        };
        format!(
            "Riešený objekt bude odkanalizovaný gravitačnou kanalizačnou prípojkou {}{chamber}. \
             Kanalizačná prípojka je so svetlosťou {dn}{fall}. Zvodové potrubia budú uložené v \
             štrkopieskovom lôžku. Prípojka je splašková, teda bude odvádzať splaškové odpadové vody. \
             Kanalizačná prípojka je vyhotovená z rúr {}.",
            fill("kam: do verejnej splaškovej kanalizácie trasovanej v priľahlej komunikácii"),
            and_list(&tzb::type_names(&ground))
        )
    };
    out.extend(cx.blocks("zti.k.pripojka", "Kanalizačná prípojka", connection));
    out.push(p(
        "Kanalizačná prípojka sa po ukončení montáže a pred zasypaním podrobí skúške \
         vodotesnosti (vodou alebo vzduchom) v zmysle STN EN 1610.",
    ));
    out.push(sub("1.2 Vnútorná splašková kanalizácia:"));
    out.push(p(
        "Splašková kanalizácia v riešenom objekte odvádza splaškové odpadové vody od \
         jednotlivých zariaďovacích predmetov. Vertikálne odpadové potrubia budú umiestnené v \
         drážkach v murive, alebo pred murivom zatvorené v sadrokartónovej predsadenej konštrukcii.",
    ));
    out.push(p(
        "Navrhované odpadové potrubia budú zaústené pod podkladným betónom prízemia do \
         zvodového potrubia a odtiaľ do kanalizačnej prípojky.",
    ));
    let stack_text = if stacks.is_empty() {
        fill("odpadové potrubia – v modeli nie sú nakreslené stúpačky K")
    } else {
        format!(
            "Odpadové potrubie ({}) bude vyvedené nad strešnú rovinu a ukončené vetracou \
             hlavicou {}, čím sa zabezpečí odvetranie kanalizácie a zamedzí vzniku podtlaku v \
             zápachových uzávierkach zariaďovacích predmetov. Pripojovacie potrubia od \
             zariaďovacích predmetov k odpadovému potrubiu budú v jednotnom spáde 3 %. Všetky \
             zariaďovacie predmety budú vybavené vhodnými zápachovými uzávierkami. Na vertikálnom \
             splaškovom odpadovom potrubí bude osadená čistiaca tvarovka a to 1,0 m nad úrovňou \
             hotovej podlahy prízemia.",
            tzb::sizes(&stacks).join(", "),
            fill("typ vetracej hlavice"),
        )
    };
    out.extend(cx.blocks("zti.k.stupacky", "Odpadové potrubia a vetranie", stack_text));
    if !ground.is_empty() {
        out.push(p(format!(
            "Navrhnuté ležaté kanalizačné potrubie bude vyhotovené z rúr {}.",
            and_list(&tzb::type_names(&ground))
        )));
    }
    if !inside.is_empty() {
        out.push(p(format!(
            "Vertikálne odpadové potrubie, vetracie potrubie ako aj pripojovacie potrubia budú \
             vyhotovené z rúr {}.",
            and_list(&tzb::type_names(&inside))
        )));
    }
    out.extend(cx.blocks(
        "zti.k.skusky",
        "Skúšky vnútornej kanalizácie",
        "Skúšky vnútornej kanalizácie sa vykonajú v zmysle STN 73 6760 (podľa technického \
         manuálu Wavin AS+, 2019):\n\n\
         - technická kontrola – vždy na nezakrytom systéme, o kontrole sa vyhotoví písomný záznam,\n\
         - skúška vodotesnosti – na novej vnútornej kanalizácii čistou vodou, potrubia nezakryté a \
         spoje prístupné; vyhovuje, ak únik vody na 10 m² vnútorného povrchu potrubia \
         neprekročí 0,5 l/h,\n\
         - skúška plynotesnosti – vzduchom po dočasnom uzavretí odpadových, pripojovacích a \
         vetracích potrubí, potrubia nezakryté a spoje prístupné; cez skúšobné viečko čistiacej \
         tvarovky s manometrom sa natlakuje na 400 Pa; vyhovuje, ak tlak za 30 minút \
         neklesne o viac ako 50 Pa."
            .to_string(),
    ));
    out.push(Block::Para(vec![Run {
        text: "Množstvo splaškových vôd v kanalizačnej prípojke vychádza z dennej potreby vody:"
            .into(),
        ..Default::default()
    }]));
    out.push(match tzb::water_demand(m) {
        Some(w) => Block::Para(vec![Run::bold(tzb::sewage_line(&w))]),
        None => p(fill("potreba vody – zadať osoby vo výpočte vodovodu (vyhl. 684/2006) a zapísať výsledky do modelu")),
    });
    out
}

/// Rain water: the roofs' areas and the flow off them.
pub fn rain(cx: &Ctx, numbered: bool) -> Vec<Block> {
    let mut out = vec![];
    if numbered {
        out.push(Block::Sub("1.3 Likvidácia dažďových vôd :".into()));
    }
    out.extend(cx.blocks(
        "zti.dazd",
        "Likvidácia dažďových vôd",
        format!(
            "Na likvidáciu dažďových vôd zo strešných plôch sú navrhnuté dažďové zvody, ktoré \
             budú zaústené {}.",
            fill("kam: na terén / do vsakovacieho systému / do dažďovej kanalizácie")
        ),
    ));
    match tzb::roof_runoff(cx.model) {
        Some((a, q)) => {
            out.push(Block::Para(vec![Run::bold(
                "Výpočet množstva dažďových vôd (STN EN 12056-3, STN 73 6760, Q = i · A · C):",
            )]));
            out.push(Block::Bullets(vec![
                vec![Run::plain(format!(
                    "odvodňovaná plocha striech (pôdorysne) A = {} m²",
                    n(a, 2)
                ))],
                vec![Run::plain(format!(
                    "intenzita dažďa i = {} l/(s·m²), súčiniteľ odtoku C = {}",
                    n(creabim_services::storm::INTENSITY, 2),
                    n(creabim_services::storm::runoff_coef(0.0), 1)
                ))],
                vec![
                    Run::plain("odtok dažďových vôd zo striech "),
                    Run::bold(format!("Q = {} l/s", n(q, 2))),
                ],
            ]));
        }
        None => out.push(p(fill("odvodňovaná plocha – v modeli nie je strecha"))),
    }
    out
}

/// The water: the service pipe, the demand, the water inside.
pub fn water(cx: &Ctx, numbered: bool) -> Vec<Block> {
    let m = cx.model;
    let sub = |t: &str| {
        if numbered {
            Block::Sub(t.to_string())
        } else {
            Block::Minor(
                t.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ')
                    .trim_end_matches(':')
                    .to_string(),
            )
        }
    };
    let sv = tzb::pipes(m, "SV");
    let service: Vec<_> = sv
        .iter()
        .copied()
        .filter(|(_, p)| tzb::in_ground(p))
        .collect();
    let inside_sv: Vec<_> = sv
        .iter()
        .copied()
        .filter(|(_, p)| !tzb::in_ground(p))
        .collect();
    let tv = tzb::pipes(m, "TV");
    let c = tzb::pipes(m, "C");
    let mut out = vec![sub("2.1 Vodovodná prípojka:")];
    let shaft = tzb::site_objects(m, "site-water-meter-shaft")
        .into_iter()
        .next();
    let text =
        if service.is_empty() {
            fill("vodovodná prípojka – v modeli nie je nakreslené potrubie SV v zemi")
        } else {
            let size = tzb::largest(&service).unwrap_or_default();
            let types = and_list(&tzb::type_names(&service));
            let shaft =
                match shaft {
                    Some((e, o)) => format!(
                " Vodovodná prípojka bude ukončená v {} vodomernej šachte ({}), s osadenou \
                 vodomernou zostavou v zmysle výkresovej dokumentácie.",
                if o.existing { "jestvujúcej" } else { "navrhovanej" },
                tzb::object_name(e)
            ),
                    None => format!(" {}", fill("vodomerná šachta – nie je v modeli")),
                };
            format!(
                "Objekt bude zásobovaný pitnou vodou z verejnej vodovodnej siete vodovodnou \
             prípojkou {size} z rúr {types}.{shaft} V mieste pripojenia vodovodnej prípojky na \
             verejný vodovod je osadený navrtávací pás so zasúvadlovým uzáverom so zemnou \
             teleskopickou súpravou.\n\nPrípojka vody je z rúr {types}, uložená v štrkopieskovom \
             lôžku s maximálnou veľkosťou zrna 20 mm a je na nej osadený vyhľadávací vodič."
            )
        };
    out.extend(cx.blocks("zti.v.pripojka", "Vodovodná prípojka", text));
    out.push(Block::Para(vec![Run::bold(
        "Prepočet potreby vody podľa vyhlášky MŽP SR č. 684/2006 Z. z. (príloha č. 1 a č. 2):",
    )]));
    match tzb::water_demand(m) {
        Some(w) => out.push(Block::Bullets(
            tzb::water_demand_lines(&w)
                .into_iter()
                .map(|l| vec![Run::plain(l)])
                .collect(),
        )),
        None => out.push(p(fill(
            "potreba vody – zadať osoby vo výpočte vodovodu (vyhl. 684/2006) a zapísať výsledky do modelu",
        ))),
    }
    out.push(sub("2.2 Vnútorný vodovod:"));
    // where the hot water is made
    let heater = tzb::heat_units(m)
        .into_iter()
        .find(|(u, ..)| creabim_core::catalogue::heat::tank_litres(u.kind).is_some())
        .map(|(_, e, o)| (tzb::object_name(e), tzb::room_of(m, o)));
    let room = heater
        .as_ref()
        .and_then(|h| h.1.clone())
        .map(|r| r.to_lowercase())
        .unwrap_or_else(|| fill("miestnosť"));
    let types = {
        let mut v = tzb::type_names(&inside_sv);
        for t in tzb::type_names(&tv) {
            if !v.contains(&t) {
                v.push(t);
            }
        }
        and_list(&v)
    };
    let inside = if inside_sv.is_empty() && tv.is_empty() {
        fill("vnútorný vodovod – v modeli nie sú nakreslené rozvody SV a TV")
    } else {
        format!(
            "Vonkajšia časť vnútorného vodovodu je vyvedená do miestnosti {room}, kde sa bude \
             nachádzať {}. Odtiaľ bude rozvod SV a TV vedený k príslušným odberným miestam. \
             Vnútorný rozvod studenej a teplej vody bude z rúr {types}, izolovaných a vedených v \
             drážke v murive pod omietkou (resp. v podlahe). Pred zariaďovacími predmetmi budú \
             osadené uzatváracie armatúry v zmysle výkresovej dokumentácie.",
            match &heater {
                Some(_) => "zásobníkový ohrievač na prípravu TV",
                None => "príprava TV",
            }
        )
    };
    out.extend(cx.blocks("zti.v.vnutorny", "Vnútorný vodovod", inside));
    let main = |p: &[(&creabim_core::Element, &creabim_core::mep::Pipe)]| {
        tzb::largest(p).unwrap_or_else(|| fill("dimenzia"))
    };
    let heating = match &heater {
        Some((name, _)) => format!(
            "Príprava TV bude zabezpečená zdrojom tepla {name} – viď PD časť Vykurovanie. \
             Hlavné potrubie SV je {} a potrubie TV zo zásobníka je {}. Pred zásobníkom budú \
             osadené uzatváracie armatúry príslušnej dimenzie a na strane SV naviac doplnené o \
             spätnú klapku a poistný ventil.",
            main(&inside_sv),
            main(&tv)
        ),
        None => format!(
            "Príprava TV bude zabezpečená {}. Hlavné potrubie SV je {} a potrubie TV je {}.",
            fill("zdroj TV – v modeli nie je zdroj tepla so zásobníkom"),
            main(&inside_sv),
            main(&tv)
        ),
    };
    let circulation = if c.is_empty() {
        " V objekte nie je uvažované s cirkuláciou TV.".to_string()
    } else {
        match tzb::system_text(m, "circulation", "C", "pump_product") {
            Some(pump) => format!(
                " V objekte je uvažované s cirkuláciou TV a bude ju zabezpečovať cirkulačné \
                 čerpadlo {pump} s časovým spínačom pre prevádzku v odberných špičkách \
                 (cirkulačný prietok {}).",
                tzb::system_num(m, "circulation", "C", "flow")
                    .map(|q| format!("{} l/s", n(q, 3)))
                    .unwrap_or_default()
            ),
            None => format!(
                " V objekte je uvažované s cirkuláciou TV, {}.",
                fill("cirkulačné čerpadlo – spustiť výpočet cirkulácie a zapísať výsledky")
            ),
        }
    };
    out.extend(cx.blocks(
        "zti.v.tv",
        "Príprava TV a cirkulácia",
        heating + &circulation,
    ));
    let ins = |p: &[(&creabim_core::Element, &creabim_core::mep::Pipe)]| {
        let v = tzb::insulations(p);
        if v.is_empty() {
            fill("hrúbka izolácie")
        } else {
            v.iter()
                .map(|t| format!("{} mm", n(*t, 0)))
                .collect::<Vec<_>>()
                .join(" / ")
        }
    };
    if !(inside_sv.is_empty() && tv.is_empty()) {
        let mut hot = tv.clone();
        hot.extend(c.iter().copied());
        out.extend(cx.blocks(
            "zti.v.izolacie",
            "Izolácie rozvodov",
            format!(
                "Rozvody budú zaizolované: SV proti roseniu izoláciou hr. {} a TV{} proti \
                 tepelným stratám izoláciou hr. {} {}.",
                ins(&inside_sv),
                if c.is_empty() { "" } else { " a C" },
                ins(&hot),
                fill("výrobok izolácie")
            ),
        ));
    }
    out.push(p(
        "Po ukončení montáže sa prevedie tlaková skúška vodovodu a dezinfekcia potrubia v \
         zmysle STN 73 6660.",
    ));
    out
}

pub fn doc(cx: &Ctx) -> Doc {
    let mut blocks = cx.classic_head("ZDRAVOTECHNIKA");
    blocks.push(Block::Para(vec![
        Run::plain(format!(
            "Projekt pre {} rieši rozvod vnútorného vodovodu a kanalizácie objektu ",
            stage_words(&cx.info.status)
        )),
        Run::bold(cx.quoted_object()),
        Run::plain("."),
    ]));
    let storeys = {
        let f = crate::summary::figures(cx.model);
        let mut s = vec![];
        if f.above > 0 {
            s.push(format!(
                "{} nadzemné podlažie{}",
                f.above,
                if f.above > 1 { "a" } else { "" }
            ));
        }
        if f.below > 0 {
            s.push(format!(
                "{} podzemné podlažie{}",
                f.below,
                if f.below > 1 { "a" } else { "" }
            ));
        } else {
            s.push("nepodpivničený".into());
        }
        s.join(", ")
    };
    blocks.extend(cx.blocks(
        "zti.uvod",
        "ZTI – úvod (napojenie objektu)",
        format!(
            "Projekt sa týka objektu {}. Objekt je napojený na elektrickú energiu z verejnej \
             siete. Likvidácia splaškových vôd bude realizovaná {}, zásobovanie pitnou vodou je z \
             {}. Objekt má {storeys}. Ako podklady slúžili výkresy architektúry v mierke 1:50 a \
             situácia daného územia.",
            cx.name(),
            fill(
                "splaškovou gravitačnou kanalizačnou prípojkou do verejnej splaškovej kanalizácie"
            ),
            fill("verejného vodovodu cez vodomernú šachtu"),
        ),
    ));
    blocks.push(Block::Chapter("1, Kanalizácia :".into()));
    blocks.extend(sewer(cx, true));
    blocks.extend(rain(cx, true));
    blocks.push(Block::Chapter("2, Vodovod :".into()));
    blocks.extend(water(cx, true));
    blocks.push(Block::Signature {
        place_date: cx.place_date(),
        name: cx.signer(Some("ZTI")),
    });
    Doc {
        look: Look::Classic,
        header: cx.classic_header(),
        blocks,
    }
}

/// "stavebný zámer a projekt stavby" of the stage.
pub fn stage_words(stage: &str) -> String {
    match creabim_core::project::stage_code(stage) {
        Some("SZP") => "stavebný zámer".into(),
        Some("SZP/PSP") => "stavebný zámer a projekt stavby".into(),
        Some("PSP") => "projekt stavby".into(),
        Some("PSO") => "projekt stavby na ohlásenie".into(),
        Some("VPP") => "vykonávací projekt".into(),
        _ => fill("stupeň dokumentácie"),
    }
}
