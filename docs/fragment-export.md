# Export pre ISOVER Fragment – Projektové hodnotenie

CreaBIM vie zapísať vykurovanú obálku budovy ako projektový súbor webovej
aplikácie ISOVER Fragment „Projektové hodnotenie“ (fragment.isover.sk),
v ktorej sa robí projektové energetické hodnotenie. Fragment hodnotenie
počíta sám; CreaBIM mu dodá to, čo pozná z modelu.

- V aplikácii: **Súbor › Export › Energetické hodnotenie pre ISOVER Fragment (.json)**.
  V stavovom riadku vypíše, čo v modeli chýba (U skladby, Uw okien…).
- Z príkazového riadku: `creabim fragment <model> <out.json>` (upozornenia na stderr).
- Vo Fragmente: Projektové hodnotenie › načítať z lokálneho súboru, potom
  skontrolovať **Kraj › Okres › Obec** (CreaBIM ich vyberie z Informácií
  o projekte, ak obec nájde – inak ich vyber) a redukčné faktory **bx**.

Kód: `crates/creabim-geom/src/fragment.rs` (`envelope` = výpočet obálky,
`project_json` = zápis do formátu Fragmentu). Rovnaký JSON môže čítať aj
iná aplikácia; štruktúra je opísaná nižšie.

## Formát súboru

Súbor je výpis formulára Fragmentu. Každá sekcia je objekt, v nej
podsekcia (niekedy s prázdnym menom `""`) a v nej polia podľa `id`
prvku formulára:

| typ poľa      | tvar                                                          |
|---------------|---------------------------------------------------------------|
| `text`        | `{"type":"text","value":"…"}`                                 |
| `number`      | `{"type":"number","value":"292.5"}` – číslo ako **text**      |
| `tel`         | `{"type":"tel","value":292.5}` – číslo ako číslo (tabuľky)    |
| `select-one`  | `{"type":"select-one","text":{},"index":i,"value":"…"}`       |
| `checkbox`    | `{"type":"checkbox","checked":true,"value":"on"}`             |
| `radio`       | `{"type":"radio","value":"on"}`                               |
| `textarea`    | `{"type":"textarea","value":"…"}` – často vnorený JSON ako text |

Riadky tabuliek majú číslo na konci mena poľa: plocha `_N`, otvor
v ploche `_N_M` (od 1).

Fragment otvorí len súbor so všetkými ôsmimi sekciami (inak hlási „projekt NEPATRÍ do tejto aplikácie“). Sekcie `tepelno_technicke` (`hodnotenie`) a `cenove_hodnotenie` (`vypocet`) sú preto v súbore aj prázdne. Overené vo Fragmente 21. 11. 2026.

Sekcie `tepelno_technicke` a `cenove_hodnotenie` sú výsledky výpočtu
Fragmentu; CreaBIM ich nevypĺňa (okrem vetrania a tabuľky 30).

### `vonk_okraj_podmienky / ""`

Obec má vo Fragmente vlastný kód `"id/teplotná oblasť/nadmorská výška"`
(napr. Dlhá `"379/1/180"`). Zoznam všetkých 2 866 obcí Fragmentu
s krajom a okresom je v `crates/creabim-geom/data/fragment-obce.tsv`
(prečítaný z formulára Fragmentu 6. 12. 2026), kód
`crates/creabim-geom/src/fragmentplace.rs`. Obec sa hľadá podľa
katastrálneho územia, potom obce z adresy (bez PSČ a čísla domu), názvu
staveniska a klimatickej lokality; rovnaké mená obcí rozlíši okres
spomenutý v adrese alebo lokalite. Ak sa nenájde, sekcia ostane prázdna
a export to napíše.

| pole | hodnota |
|---|---|
| `kraj`, `okres`, `valal` | select: kód a poradie v zozname Fragmentu |
| `vonk_podm_switch` | `false` (nie manuálne zadanie) |
| `vypoctove_oblasti` | teplotná oblasť (zoznam 1…5, 0) |
| `nadmorska_vyska` | m n. m. z kódu obce |
| `vonk_teplota` | ⌊θ oblasti + Δθ · (h − 100)/100⌋ ako vo Fragmente (oblasť 1: −10/−1,0; 2: −12/−0,5; 3: −13/−0,3; 4: −14/−0,2) |
| `vonk_vlhkost` | ako ju Fragment ukazuje pre θe −11 … −17 °C (83,41 … 85,13 %) |

### `popis_zakazky / ""`

| pole | z CreaBIM (Údaje o stavbe) |
|---|---|
| `nazov_stavby` | názov stavby, inak názov projektu |
| `adresa` | adresa stavby |
| `investor` | stavebník (client) |
| `meno_projektanta` | zodpovedný projektant, inak hlavný architekt |
| `firma` | kancelária |

### `vnut_okraj_podmienky / ""`

`standart_podmienky` = zapnuté (20 °C, 50 %, neprerušované vykurovanie –
predvolené hodnoty Fragmentu).

### `vyhrievane_plochy`

`podlazia`:

| pole | význam | z CreaBIM |
|---|---|---|
| `druh_budovy` | 0 rodinné domy, 1 bytové domy, 2 administratívne, 3 školy, 4 nemocnice, 5 hotely a reštaurácie, 6 športové haly, 7 obchody | podľa „Využitie budovy“ (text) |
| `pocet_podlazi` | počet vykurovaných podlaží | podlažia s vykurovanou miestnosťou |
| `priemerna_vyska_podlazi` | m | objem / plocha vykurovaných miestností |
| `bud_orient` | natočenie | 0 (orientácia je pri každej ploche) |
| `ucel_budovy` | 0 nová budova, 1 rekonštrukcia | 0 |
| `VZrozmer`, `SJrozmer` | rozmer Z–V a J–S, m | vonkajšie líce obvodových stien, podľa skutočného severu |
| `Z_rozmer` | výška, m | od podlahy najnižšieho vykurovaného podlažia po najvyšší vrch steny |

`teple_plochy` (riadok na podlažie): `meno_i`, `pocet_i`, `dlzka_i`,
`sirka_i` (dĺžka = plocha, šírka = 1), `plocha_i`, `inTemp_i` (20);
súčty `pocet_teplovymenna_plocha`, `celkova_teplovymenna_plocha`.

`teple_objemy`: `omeno_i`, `opocet_i`, `oplocha_i`, `vyska_i`, `objem_i`,
`oinTemp_i`; súčty `pocet_vykurovany_objem`, `celkovy_vykurovany_objem`.

Plocha miestnosti = čistá podlahová plocha z CreaBIM, výška = svetlá
výška miestnosti.

### `Skladba / stavby` – plochy obálky

| pole | význam |
|---|---|
| `druh_plochy_N` | druh plochy (tabuľka nižšie), `index` = kód − 1 |
| `meno_N` | meno prvku v CreaBIM (stena, doska, strecha) |
| `pocet_N` | 1 |
| `dlzka_N`, `sirka_N` | stena: dĺžka a výška; vodorovná plocha: obdĺžnik s rovnakou plochou |
| `orient_N` | `360` = H (vodorovne, index 0), inak `0`…`315` po 45° (index 1–8: S, SV, V, JV, J, JZ, Z, SZ) |
| `plocha_N` | plocha bez otvorov, m² |
| `u_N` | U skladby, W/(m²K) – z vrstiev a λ materiálov (STN EN ISO 6946) |
| `ua_N`, `bxua_N` | U·A, bx·U·A |
| `bx_N` | 1 (nastav vo Fragmente, „redukčné faktory bx“) |
| `obal_N` | patrí do obálky |
| `tvar2D3D_N` | JSON: obdĺžnik `obdlznik_plocha_usek_AxDx_Dx_Cx` (dĺžka) × `…AyBy_By_Cy` (výška) |
| `konstrukcia_N` | JSON: `Uval`, `Rval` (R vrstiev), `hrubka` (mm), `file` (prázdne), `konstrukcia` (meno skladby), `sumarizacia` („materiál (hrúbka[cm])“, hrúbka v mm ako vo Fragmente) |
| `pocet_otvory_N`, `celkova_plocha_otvory_N`, `celkovo_bxua_otvory_N` | súčty otvorov |
| `fix_*`, `z3D_N` | ako vo vzore Fragmentu pre stenu (fix_dlzka 1, ostatné 0, 3D vypnuté) |

Súčty: `pocet_steny`, `celkova_plocha_panely`, `celkovo_bxua`,
`sumar_pocet_otvory`, `celkova_plocha_vsetky_otvory`,
`celkovo_bxua_vsetky_otvory`, `celkovo_plocha_obalky`, `celkovo_bxua_vsetko`.

#### Druh plochy (zoznam Fragmentu = riadky STN 73 0540-2)

| kód | skratka | Fragment | CreaBIM priradí |
|---|---|---|---|
| 1 | VSS | vonkajšia stena a šikmá strecha nad obytným priestorom so sklonom > 45° | obvodová stena pri vykurovanej miestnosti; strecha strmšia ako 45° |
| 2 | PSS | plochá a šikmá strecha ≤ 45° | strecha nad vykurovanou miestnosťou bez stropu nad ňou |
| 3 | SVP | strop nad vonkajším prostredím | podlaha vyššieho podlažia, pod ktorou nie je miestnosť |
| 4 | SNP | strop pod nevykurovaným priestorom | doska vyššieho podlažia, nad ktorou nie je miestnosť (podkrovie) |
| 5 | VSH | vnútorná stena s vodorovným tepelným tokom | stena medzi vykurovanou a nevykurovanou miestnosťou (garáž) |
| 6 | VDH | vnútorný strop, tok zdola nahor | doska pod nevykurovanou miestnosťou nad vykurovanou |
| 7 | VHD | vnútorný strop, tok zhora nadol | podlaha nad nevykurovanou miestnosťou |
| 8 | SZ1 | stena k zemine, hĺbka do 0,5 m | časť obvodovej steny pod terénom |
| 9 | SZ2 | stena k zemine, hĺbka 0,5–2,0 m | 〃 |
| 10 | SZ3 | stena k zemine, hĺbka nad 2,0 m | 〃 |
| 11 | PV1 | podlaha na teréne do 0,5 m pod terénom a do 2,0 m od vnútorného povrchu vonkajšej steny | pás podlahy najnižšieho podlažia do 2,0 m od vnútorného líca obvodových stien (pod stenami tiež) |
| 12 | PVT | podlaha na teréne – ostatné | zvyšok podlahy; celá podlaha, ak je hlbšie ako 0,5 m pod terénom |

Hĺbka terénu = najnižší bod terénu pri stavbe (ak je terén v modeli),
inak ±0,000.

#### Otvory `_N_M`

| pole | význam |
|---|---|
| `druh_otvoru_N_M` | 1 OK okno, 2 SO strešné okno, 3 PD presklené dvere, 4 DV plné dvere, 5 PR poklop, 6 PS presklená stena; `index` = kód − 1. CreaBIM: okno → 1, dvere so solárnym faktorom g → 3, ostatné dvere → 4 |
| `omeno_N_M` | meno otvoru |
| `opocet_N_M` | 1 (každý otvor zvlášť) |
| `osirka_N_M`, `ovyska_N_M`, `oplocha_N_M` | m, m² |
| `tvar2D_N_M` | JSON: `pole: [{x, y}]` – ľavý dolný roh od ľavého konca plochy pri pohľade zvonku a od spodku plochy |
| `ou_N_M` | Uw z vlastností okna/dverí (údaj výrobcu); 0, ak chýba |
| `oua_N_M`, `obx_N_M`, `obxua_N_M` | U·A, bx (1), bx·U·A |
| `osolar_N_M` | počítať solárne zisky (okná a presklené dvere) |
| `okonstrukcia_N_M` | prázdne (Ug, Uf, Ψg CreaBIM zatiaľ nemá; Fragment ich tu môže mať) |

`osklon_N_M` (Sklo %, podiel zasklenia pre solárne zisky) = plocha skla
okna/dverí podľa ich modelu (rám, priečky, krídla) / plocha otvoru; plné
dvere 0. Bez neho Fragment dosadí 10 %.

## Ako CreaBIM počíta obálku

- **Vykurované** sú všetky miestnosti okrem garáže a vonkajších priestorov
  (lódžia, terasa, balkón).
- **Obvodové steny**: steny, ktoré má výkres situácie za obvodové, a len
  tá ich časť, ktorá susedí s vykurovanou miestnosťou. Dĺžka na vonkajšom
  líci od rohu po roh, výška od podlahy po podlahu ďalšieho podlažia
  (najvyššie podlažie: jeho výška). Orientácia podľa smeru von a
  skutočného severu.
- **Podlaha**: doska, na ktorej vykurovaná miestnosť stojí; jej obrys, ak
  na nej stoja len vykurované miestnosti, inak plochy miestností.
- **Strop / strecha**: doska nasledujúceho podlažia nad miestnosťou, inak
  strecha nad ňou (plocha miestností / cos sklonu).
- **U** skladby: z vrstiev a λ materiálov, odpory pri povrchu podľa
  STN EN ISO 6946 (rovnaké ako vo vlastnostiach skladby v CreaBIM).

## Čo ešte nie je

- výber obce (Fragment má vlastné kódy obcí),
- Ug / Uf / Ψg a podiel zasklenia okien,
- účinnosť a príkon centrálnych jednotiek ATREA (nie sú v katalógu; doplň ich vo Fragmente z technického listu),
- tepelné mosty (Fragment: paušálne ΔU 0,05 alebo presne).

## Vetranie a rekuperácia

Fragment počíta mernú tepelnú stratu vetraním

H_v = n · 0,333 · bi · V_b · (i + r · (1 − η)),  i = 1 − r

(n intenzita výmeny vzduchu, normatívne 0,5 1/h; bi podiel vnútorného
vzduchu, 0,75 nové rodinné domy, 0,8 ostatné; V_b vykurovaný objem;
r podiel výmeny rekuperáciou; η účinnosť rekuperácie). Ak sú v modeli
osadené jednotky rekuperácie (Návrh rekuperácie), export zapíše do
`tepelno_technicke / hodnotenie`:

| pole | hodnota |
|---|---|
| `pomerRekuperacia_ExaktNormat` | `exaktne` |
| `pomerRekuperacia_Exaktne`, `pomerRekuperacia` | r = prietok cez výmenníky / (n · bi · V_b), najviac 1 |
| `pomerInfiltracia` | 1 − r |
| `ucinnostRekuperacia` | η vážená prietokom, ak ju katalóg pozná |
| `podiel_vnutorneho_vzduchu_Normat` | bi, s ktorým sa r počítalo (0,75 / 0,8) |
| `Intenzita_vymeny_vzduchu_ExaktNormat`, `_Exaktne` | len ak jednotky dajú viac vzduchu ako n · bi · V_b: `exaktne`, n = Q / (bi · V_b) |

Ak je prietok jednotiek väčší ako normatívna výmena (pri RD Baláž
0,5 · 0,75 · 406,234 = 152,338 m³/h, t. j. od 8 jednotiek VENTO), celá
výmena ide cez výmenníky (r = 1) a Fragment dostane skutočnú intenzitu
výmeny n, takže H_v = 0,333 · Q · (1 − η) a počet jednotiek sa v PEHA
prejaví aj nad touto hranicou (George 2026-12-08). Overené v ISOVER PEHA
8. 12. 2026: polia sú vo formulári `tepelno_technicke`, fieldset
`hodnotenie`, PEHA ich pri načítaní prevezme a H_v ide priamo do
potreby tepla na vykurovanie.

Prietok: lokálna jednotka v obvodovej stene `qRekuperacia` (pár
v protichode 2 × to), centrálna jednotka súčet prívodných vyústok.
Blauberg VENTO Expert A50-1 W V.3: 25 m³/h, 8,5 W (technický list),
η = 0,72 pri páre 40–50 m³/h (DIBt Z-51.3-399). Bez jednotiek v modeli
ostáva Fragmentu jeho normatívne r = 0 (prirodzené vetranie).

Vyhl. 364/2012 Z. z. v znení 35/2020, príloha 1, pozn. q): v budovách
s takmer nulovou potrebou energie sa požaduje rekuperácia s účinnosťou
najmenej 60 %. Energiu na vetranie (ventilátory) počíta pozn. h), m)
podľa STN EN 16798-5-1 – v pomocníkovi tabuľky 30 je to riadok
„Chladenie a vetranie“.

## Tabuľka 30 (Potreba primárnej energie)

Fragment načíta aj hodnoty tabuľky 30 zo súboru a po CALC ich ponechá,
ale potrebu energie v riadkoch počíta sám (z obce, mesačnou metódou).
Preto ich CreaBIM do súboru nezapisuje. Pomocník
**Súbor › Export › Tabuľka 30 pre ISOVER Fragment…** zoberie potrebu
energie z Fragmentu a rozdelí ju podľa zdroja tepla:

- elektrická energia = potreba / faktor transformácie,
- pri tepelnom čerpadle energia prostredia (stĺpec „Energetický nosič n“) = potreba − elektrina,
- ostatné stĺpce 0,
- riadok **Chladenie a vetranie**: elektrina ventilátorov rekuperácie =
  príkon × hodiny prevádzky / A_b (príkon sa predvyplní z jednotiek v modeli),
- **fotovoltika** vyrobená na mieste a spotrebovaná v budove (kWh/a,
  mesačná bilancia) sa odpočíta od elektriny riadkov vykurovanie, teplá
  voda, vetranie (príloha 3, pozn. z)); prebytok do siete primárnu
  energiu neznižuje. Vo Fragmente sa FV nezadáva aj ako „sekundárny
  zdroj“ (Q_sek), inak by bola započítaná dvakrát,
- **piecka na tuhé palivo** popri zdroji tepla: teplo z piecky = potreba ×
  podiel, energia v dreve (stĺpec „Drevo“) = teplo / účinnosť, tepelné
  čerpadlo dostane zvyšok. Mimo zabudovaného vykurovania sa počíta len na
  plochu, ktorú vykuruje, najviac 20 % ročnej potreby (príloha 3, pozn. g);
  poznámka menuje teplovzdušný krb, piecka sa berie rovnako). Predvolí sa
  z komína na tuhé palivo, ktorý má v modeli zadaný menovitý príkon,
- pod tabuľkou je celková primárna energia = 2,756 × elektrina + 1,001 ×
  drevo a neobnoviteľná = 2,104 × elektrina, obe s triedou.

### Vyhláška 385/2026 Z. z. (mení 364/2012, účinná od 1. 1. 2027)

Prečítané 30. 12. 2026 z príloh (slov-lex, 20270101_5925396-2.pdf):

- faktory (príloha 2, celkový / neobnoviteľný): elektrina 2,756 / 2,104,
  kusové drevo, štiepka, pelety 1,001 / 0; účinnosť kotla kusové drevo
  0,70, pelety 0,86; výhrevnosť 3,19 a 4,72 kWh/kg,
- horné hranice tried (príloha 3, tab. F): rodinné domy A0+ 39, A0 49,
  A 54, A1 108, B 216, C 324, D 432, E 540; ostatné druhy v `rating()`,
- energia prostredia tepelného čerpadla sa neráta: primárna energia ide
  z upravenej dodanej energie, bez OZE na mieste (príloha 4, kroky 11
  a 13, tab. 8 riadok 12); tepelné čerpadlo je obnoviteľný zdroj na výrobu
  tepla (vysvetlivky k prílohe 9, bod 12),
- **rozpor vo vyhláške**: ukazovateľ je podľa § 2 ods. 1 celková primárna
  energia, ale príloha 4 (krok 14) a príloha 5 (pozn. 14) porovnávajú so
  škálou neobnoviteľnú. Program ukáže obe, farba ide podľa celkovej,
- A0+ žiada aj o 20 % viac OZE na mieste, ako budova potrebuje (príloha 5,
  pozn. 15), preto ho program z čísla sám neurčí.

Fragment môže ešte počítať s elektrinou 2,2 a starými hranicami.

Faktory sú z prílohy 2 vyhlášky (TČ vzduch–voda
radiátory 2,6 / nízkoteplotné 2,9, vzduch–vzduch 4,0, zem–voda 2,9 / 3,4,
voda–voda 3,4 / 3,9, elektrické vykurovanie a ohrev vody 0,99); dajú sa
prepísať SCOP výrobcu. Ak je v modeli alebo v okne Zdroj tepla navrhnuté
tepelné čerpadlo, doplnia sa jeho vlastné sezónne faktory z katalógu
(príloha 2, pozn. j)): vykurovanie SCOP podľa EN 14825, priemerná klíma,
pri prívode do 35 °C hodnota W35, nad 35 °C W55; teplá voda COP podľa
EN 16147 pri vnútornej jednotke so zásobníkom, inak priemer vyhlášky. Zdroj sa predvolí z modelu: vonkajšia jednotka TČ
vzduch–voda, pri podlahovom vykurovaní v niektorej miestnosti nízkoteplotné;
teplú vodu ohrieva TČ, ak je v modeli jej jednotka so zásobníkom alebo
zásobník TV, inak elektricky.

### Stavitel (3D) – `tvar2D3D_N.tvar3D.pole[]`

Každá plocha nesie svoju polohu pre 3D „Stavitel“ Fragmentu (three.js:
x na východ, y hore, z na juh, m; začiatok = západný a severný okraj
budovy a spodok najnižšej plochy). Stena: `position` = jej ľavý koniec
zvonka na vonkajšom líci a spodok podlažia (stena k zemine pod terénom,
zvyšok nad ním), `rotation._y` = smer steny v pôdoryse; otvory v nej
(`tvar2D_N_M.pole`) sú od jej ľavého spodného rohu. Podlaha, strop,
strecha: obdĺžnik rovnakej plochy (dĺžka × šírka z tabuľky) v rohu
obrysu, `rotation._x` = 90°, `_z` = −smer dlhšej strany; PV1 vedľa PVT.
Šikmé strechy sú v Staviteli vodorovne.

### `tepelno_technicke / hodnotenie / txt_popis_budovy` – Popis budovy

Textové pole „Popis budovy“ (textarea) sa vyplní z modelu
(`creabim-geom/src/fragmentdesc.rs`): účel a druh budovy, umiestnenie
(obec, k. ú., parcela), vonkajšie rozmery a zastavaná plocha, podlažnosť,
vykurovaná plocha a objem, založenie, obvodové steny, strecha, obalové
konštrukcie s U váženým plochou a ich skladbami, tepelné izolácie, okná
(Uw) a dvere (Ud), zdroj tepla, spôsob vykurovania, príprava TV,
vetranie a pri rodinných a bytových domoch veta, že chladenie, vetranie
a osvetlenie sa nehodnotia. Čo v modeli nie je, sa vynechá a export to
vypíše medzi upozorneniami.
