# Dvere a okná

Dvere a okná sú osadené v stene: vyrežú v nej otvor a posúvajú sa s ňou.

## Umiestnenie {#placing-them}

Zvoľte nástroj **Dvere** alebo **Okno** a kliknite na stenu, v pôdoryse, reze, pohľade alebo v 3D. Vo voľbách nástroja zvoľte **Typ** a umiestnite dvere či okno tohto typu, alebo tam pred kliknutím zadajte **Šírku**, **Výšku** a **Parapet** (zadanie rozmeru zruší typ, ako pri hrúbke steny). Rovnaké nastavenia sú na záložke **Ďalší prvok** vo *Vlastnostiach*.

Pred kliknutím ukazuje **náhľad** presne, čo sa umiestni: rám a rez cez celú stenu, v pôdorysoch aj v 3D. Mimo steny hlási *Presunúť na stenu*. Dvere či okno zostávajú v svetlej dĺžke steny: zastavia sa pri stene napojenej v rohu namiesto toho, aby do nej vrezali.

## Zmena {#changing-them}

Vyberte ich, potom:

- vo *Vlastnostiach* nastavte *Šírku*, *Výšku* a *Parapet* (výšku spodnej hrany nad spodkom steny);
- ťahaním pozdĺž steny ich posuniete (zostanú v stene);
- ťahaním úchytov ostenia ich rozšírite, úchytmi nadpražia a parapetu zmeníte výšku, v pôdoryse alebo v 3D;
- zvoľte materiál a rám: *Šírka rámu* a *Hĺbka rámu*, pri oknách *Polia vodorovne* a *Polia zvislo*.

## Oblúky, trojuholníky a iné ukončenia {#arches-triangles-and-other-heads}

*Horné ukončenie* vo *Vlastnostiach* určuje, ako sú dvere, okno alebo prázdny otvor ukončené hore: rovno, segmentovým, polkruhovým, eliptickým alebo lomeným oblúkom, trojuholníkom, skosenými či zaoblenými rohmi, šikmo, alebo je celý otvor kruhový (okná a prázdne otvory). Pod ním je výška ukončenia nad koncom zvislých strán (alebo polomer rohu); ak ju nezmeníte, riadi sa šírkou. Výška otvoru sa vždy meria po jeho najvyšší bod.

Tvar sleduje stena, rám, zasklenie, krídlo, ostenia, pohľady, výpis okien a dverí, plochy aj export IFC. Rovnaká voľba je v lište nástroja pred vložením otvoru, v type dverí a okien a v editore okna a dverí. Preklad nad otvorom zostáva rovný, nad jeho najvyšším bodom.

## Garážové brány {#garage-doors}

*Druh dverí* zmení dvere na garážovú bránu, v lište nástroja *Dvere* pred vložením alebo neskôr vo *Vlastnostiach*: sekčná, rolovacia, výklopná alebo bočná posuvná doľava či doprava. *Bežné dvere* ju zmenia späť. Nová brána má 2500 × 2125 mm; šírku a výšku môžete zadať ľubovoľne.

- **Panely**: drážkované lamely, hladké, s V-drážkou alebo s okienkami v hornom paneli, a ich počet.
- **Sekčná**: vedenie štandardné, pre nízke nadpražie alebo so zvýšeným zdvihom a *Integrované dvere* pre peších, s ich šírkou a polohou pri pohľade zvnútra.
- **Rolovacia**: box vnútri alebo vonku. **Výklopná**: s presahom von alebo zásuvná pod strop.
- **Priestor nad otvorom, do garáže, vedľa otvoru**: koľko miesta brána potrebuje. Hodnoty sú orientačné podľa druhu brány; prepíšte ich podľa podkladov výrobcu. Vedenie aj box sa podľa nich vymodelujú.

Garáž je na strane, na ktorú je brána otočená: prevrátite ju `Medzerníkom`. Pôdorys kreslí zavretú bránu a tenkou čiarou s dvoma bodkami to, čo je nad rezom: vedenie a otvorenú bránu alebo box rolety. Pri bočnej posuvnej je šípka smeru posunu. Výpis dverí uvádza druh, povrch a potrebný priestor.

## Posuvné dvere {#sliding-doors}

*Druh dverí* v lište nástroja *Dvere* alebo neskôr *Otváranie* vo *Vlastnostiach* zmení dvere na posuvné: **po stene** na koľajnici pred ňou, alebo **do puzdra** zabudovaného v stene. *Otočné na pántoch* ich zmení späť. *Dve krídla* sa od stredu posúvajú na obe strany.

- **Šírka a výška** sú rozmery čistého priechodu. Krídlo, otvor aj stavebný otvor pre puzdro sa z nich dopočítajú a *Vlastnosti* ich ukazujú.
- **Puzdro**: do muriva alebo do SDK, hrúbka 100 mm pre hotovú stenu od 125 mm alebo 75 mm pre stenu od 100 mm. *Odsadenie od stredu steny* ho posunie v hrubšej stene. Ak je stena tenká, krátka alebo zavadzia iný otvor, objaví sa upozornenie.
- **Po stene**: *Krídlo širšie o* určuje, o koľko krídlo prekrýva priechod na oboch stranách spolu.

`Shift+Medzerník` otočí smer posunu, `Medzerník` stranu steny, po ktorej krídlo ide. Pôdorys kreslí zavreté krídlo, čiarkovane otvorené a šípku smeru posunu. Rovnakú šípku majú posuvné krídla okien. Puzdro je duté v pôdoryse, reze aj v 3D, preklad ide ponad celý stavebný otvor, výkaz ho počíta v *Puzdrách posuvných dverí* a výpis dverí uvádza jeho rozmery.

## Prevrátenie, ľavé/pravé a otváranie {#flip-hand-and-swing}

Dvere majú **stranu závesov** (na ktorom ostení sú pánty) a **smer otvárania** (na ktorú stranu sa otvárajú). *Vlastnosti* uvádzajú napríklad *Zavesené vpravo, dnu*.

- `Medzerník` alebo *Prevrátiť › Otváranie* vo *Vlastnostiach* prevráti smer otvárania.
- `Shift+Medzerník` alebo *Prevrátiť › Ľavé/pravé* prehodí stranu závesov. *Zavesené* ukáže výsledok, napríklad *vľavo, dnu*.
- Okno sa prevracia dnu a von `Medzerníkom` alebo cez *Prevrátiť dnu / von* vo *Vlastnostiach*.

![Vybrané dvere so Zavesené a prevrátením Ľavé/pravé a Otváranie vo Vlastnostiach](img/door-flip.jpg)

## Značky a výkazy {#tags-and-schedules}

Nástroj **Značka** označí dvere alebo okno jeho označením (D01, O-01). *Označiť všetko* (`Shift+T`) alebo *Označiť otvory* v hlavičke pohľadu označí naraz všetky v pohľade. Výkaz dverí alebo okien ich vypíše všetky a rozmery môžete upravovať v tabuľke. Pozri [Značky](tags) a [Výkazy](schedules).

## Prázdne otvory {#holes-with-nothing-in-them}

Na prázdny otvor v stene použite nástroj **Otvor v stene**. Pozri [Otvory, otvory v stenách a šachty](holes).
