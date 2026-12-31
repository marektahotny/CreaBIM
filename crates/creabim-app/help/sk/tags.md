# Značky

**Značka** je popis, ktorý číta údaje z prvku, na ktorý ukazuje: [označenie](marks) dverí (D01), okna (O-01), materiál a hrúbku steny, hrúbku a sklon strechy, profil stĺpa, rozmer nosníka, označenie typu nábytku alebo zariaďovacieho predmetu (E01 pre typ zásuvky, L01 pre svietidlo). Zmeňte prvok a jeho značka sa zmení.

## Označovanie {#tagging}

1. Zvoľte nástroj **Značka**.
2. Kliknite na ľubovoľný prvok: dvere, stenu, strechu, nosník, komín, základ, potrubie, armatúru, žľab, spevnenú plochu, kus nábytku...
3. Kliknite, kam má ísť jeho značka.

Keď nie je nič vybrané, `T` zvolí nástroj Značka.

**Označiť všetko** (karta *Anotácie*, `Shift+T`) označí každé dvere, okno, zariaďovací predmet a miestnosť v pohľade v popredí, ktoré ešte nemajú značku. **Označiť otvory** v hlavičke pohľadu označí len dvere a okná a **Označiť predmety** každú zásuvku, vypínač, svietidlo, vpust, vykurovacie teleso a ďalší prvok TZB na jeho podlaží; nábytok a sanitárnu keramiku označujte jednotlivo.

## Čo značka popisuje {#what-a-tag-describes}

**Zobrazuje** vo voľbách nástroja určuje, čo popisujú nové značky: ID prvku (jeho označenie), názov, typ alebo výrobok, materiál, skladbu, rozmer, prieduch, hrúbku, šírku, výšku, dĺžku, plochu, objem, hmotnosť, sklon, podlažie, hornú a spodnú hranu, os, systém a izoláciu potrubia, súčiniteľ U, požiarnu odolnosť. Vyberte jeden alebo viac parametrov; značka napíše každý na samostatný riadok, ID prvku ako prvé. Parameter, ktorý prvok nemá, vynechá.

*Vlastnosti* umiestnenej značky uvádzajú, čo jej prvok má, aj s hodnotami: zaškrtnite, čo má značka zobrazovať, a šípkou posuniete riadok vyššie. Ak prvok ešte nemá ID, zadáte ho tam v poli **ID prvku**; je to to isté označenie ako vo *Vlastnostiach* prvku. Keď nie je zaškrtnuté nič, značka uvádza zvyčajný text prvku. **Rovnako pre podobné značky** dá rovnaké riadky všetkým značkám rovnakého druhu prvkov v pohľade.

Hodnoty sa čítajú z modelu, takže sa menia s ním. Plochy a objemy sú z vlastných rozmerov prvku; kde z nich nevychádza presná hodnota (stena pod šikmou strechou), značka ich neponúka.

## Značky v legende materiálov {#tags-in-the-legend-of-materials}

Značka umiestnená vo výkrese ide aj do legendy materiálov na jeho hárku: značka tak, ako je nakreslená, a vedľa nej popis. Vo *Vlastnostiach* značky ju v časti **Legenda materiálov** zapnete alebo vypnete, napíšete vlastný popis a zaškrtnete, ktoré parametre prvku majú za ním nasledovať. Keď nezadáte nič, legenda uvedie zvyčajný popis prvku. Značky s rovnakým textom na rovnakom druhu prvku sú jeden riadok, takže zmena platí pre všetky.

Značky dverí, okien, klampiarskych výrobkov, prekladov, vencov a prvkov krovu majú vlastné zoznamy a v legende nie sú, kým ich nezapnete. *Vlastnosti* samotnej legendy uvádzajú značky z výkresov vedľa nej: odškrtnutím značku vynecháte, kliknutím na jej popis ju vyberiete.

## Značky materiálu {#material-tags}

**Číta** vo voľbách nástroja určuje, čo značka uvádza: **Označenie** (označenie prvku alebo jeho rozmer) alebo **Materiál**. Značka materiálu uvádza materiál prvku, alebo pri vrstvenej stene, doske či streche jej vrstvy, každú na riadku s hrúbkou, zvonka dnu. Sleduje model, keď sa skladba zmení. *Vlastnosti* umiestnenej značky ju prepnú na jedno alebo druhé.

Označenie objektu patrí jeho typu, takže každá dvojzásuvka má rovnaké označenie. Označenia začínajú písmenom kategórie: E elektroinštalácia, L osvetlenie, P zdravotechnika, M vykurovanie a vetranie, S sanitárna keramika, K kuchyňa, F nábytok. Číslujú sa v poradí názvov typov. [Výkazy nábytku a zariaďovacích predmetov](schedules) zobrazujú tie isté označenia.

## Presun a štýl {#moving-and-styling}

- Ťahaním značku presuniete. Presúva sa aj so svojím prvkom.
- Vyberte značku a uvidíte úchopy na jej odkazovej čiare: štvorcovým nasmerujete odkazovú čiaru na iné miesto, okrúhlym ju zalomíte. **Vyrovnať odkazovú čiaru** a **Odkazová čiara späť do stredu** vo *Vlastnostiach* to vrátia.
- **Koniec odkazovej čiary** vo *Vlastnostiach* dá na odkazovú čiaru šípku, bodku alebo iné zakončenie; *Podľa štýlu* to nechá na štýl značky, ktorý kreslí obyčajnú čiaru, pokiaľ zakončenie nenastavuje.
- Vo voľbách nástroja vyberte **Štýl** pre nové značky alebo zmeňte štýl značky vo *Vlastnostiach*. Štýl určuje tvar značky (kruh, šesťuholník a ďalšie), text a farbu. Pozri [Štýly popisov](styles).

Prvok so zadaným [označením](marks) zobrazuje toto označenie vo svojich značkách bez ohľadu na druh: stena označená WT1 uvádza WT1 namiesto hrúbky.

Odstránením prvku sa odstránia aj jeho značky.
