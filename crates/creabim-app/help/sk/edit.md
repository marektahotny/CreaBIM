# Kopírovanie, vkladanie, odstraňovanie a krok späť

## Späť a znovu {#undo-and-redo}

Každú zmenu možno vrátiť: `Ctrl+Z` vráti, `Ctrl+Y` (alebo `Ctrl+Shift+Z`) zopakuje. Ponuka *Upraviť* povie, čo sa vráti („Späť Posunúť stenu“). Ťahanie, posun alebo zmena hodnoty je jeden krok. História sa ukladá v súbore projektu, takže je k dispozícii aj po opätovnom otvorení.

## Kopírovanie, vystrihnutie a vloženie {#copy-cut-and-paste}

- `Ctrl+C` skopíruje výber, `Ctrl+X` ho vystrihne a `Ctrl+V` ho vloží späť na to isté miesto. Steny si ponechajú dvere a okná.
- Potom stlačte `M` alebo `G` a vloženú kópiu posuňte na miesto.
- Kópia je text, takže ju môžete vložiť aj do druhého okna CreaBIM.

`Shift+D` (duplikovať) skopíruje a hneď začne kópiu posúvať. Pri Posune `Ctrl` zanechá kópiu pri každom kliknutí.

## Odpútať prvok od toho, z čoho vznikol {#detach}

Zábradlie na schodisku, profil ťahaný po stene, zateplenie a omietku okolo stĺpa alebo trámu a vikier tvaruje prvok, z ktorého vznikli. Ak ich chcete upraviť sami, vyberte prvok a vo *Vlastnostiach* stlačte *Odpútať*.

- Prvok ostane presne tam, kde je, s rovnakými rozmermi. Ďalej ho upravujete úchytmi a vo *Vlastnostiach* ako každý iný prvok a zmena schodiska, steny, stĺpa alebo hlavnej strechy ho už nemení.
- Podlažie si ponechá, takže sa posúva s ním.
- *Vlastnosti* ukazujú, že je odpútaný. Tlačidlo *Znova naviazať* väzbu obnoví; ručné zmeny polohy a rozmerov sa tým stratia.
- Z **vikiera** ostanú bežné steny a strecha, takže jeho bočnice nemusia byť rovnaké. Samotný vikier drží otvor v hlavnej streche: zmeníte ho ťahaním jeho rohov. Bočnica stále končí na hlavnej streche ako každá stena pripojená na strechu; ak má mať vlastnú pätu, pripojenie zrušte vo *Vlastnostiach* steny.
- Pri stĺpe alebo tráme odpúta tlačidlo *Odpútať* v riadku *Izolácia* všetky jeho dosky naraz.

Niektoré prvky si ponechajú časť väzby na to, na čom visia:

- **Dažďový zvod** odpútaný od fasády má vlastnú trasu od žľabu dole. Jeho body ťahajte v reze, pohľade alebo v 3D, alebo nastavte odskoky vo *Vlastnostiach*; *Pridať odskok* vloží ďalšie dve kolená. Voľba *Na strechu* ho ukončí nad terasou alebo nižšou strechou, ktorej žľab potom počíta aj s jeho vodou. *Správa › Kontroly modelu › Kontrola zvodov* vyberie zvody, ktoré prechádzajú budovou; vo *Vlastnostiach* potom môžete budovu obísť alebo zvod ukončiť na nižšej streche.
- **Podhľad presahu** si pri zmene strechy ponechá obrys aj výšky. Ťahajte jeho rohy, alebo klávesom `Tab` pridávajte a odstraňujte body.
- **Priehradový väzník** si ponechá prúty tak, ako sú rozložené. Ich konce ťahajte v reze, pohľade alebo v 3D; koniec prúta sa prichytí na blízku pásnicu alebo uzol. *Vlastnosti* prúty vypíšu, dajú sa tam zmeniť ich rozmery, pridať ďalšie a odstrániť. Reakcie aj hmotnosť sa počítajú z prútov, ktoré väzník má.
- **Tvarovky** na potrubí sa volia na každom jeho konci: vo *Vlastnostiach* tlačidlom *Zvoliť ručne*, potom z ponuky výrobcu alebo napísaním. Výkazy, výmera aj pôdorys majú potom tie.

*Správa › Kontroly modelu › Ručne upravené prvky* vypíše všetky odpútané prvky. Kliknutím na názov sa prvok ukáže a dá sa odtiaľ znova naviazať.

## Vytvarovať stenu, strechu alebo schodisko bodmi {#own-shape}

Skúste to skôr než voľný tvar: prvok si nechá rozmery, vrstvy, napojenia aj výpočty a ručne upravíte len tvar, ktorý potrebujete.

- **Stena**: *Vlastný obrys vrchu* a *Vlastný obrys spodku* vo *Vlastnostiach* dajú rovnej stene body pozdĺž vrchu alebo spodku: štít, šikmina, zalomenie, stupne. Ťahajte ich v reze, pohľade alebo v 3D, alebo zadajte ich polohu pozdĺž steny a výšku. *Sklon steny* nakloní celú stenu, *Vnútorné líce* len toto líce, takže sa stena smerom hore zužuje alebo rozširuje. Mení sa hrúbka jadra, ostatné vrstvy si hrúbku držia.
- **Strecha**: *Vlastné roviny* urobí z každej strešnej plochy samostatnú rovinu. Vyberte ju a nastavte spodnú hranu, sklon a smer, alebo ju rozdeľte a jednu polovicu zdvihnite. Stred roviny ťahajte hore a dole, rohy v pôdoryse. *Spojiť* posunie spoločné rohy tam, kde sa roviny naozaj pretínajú.
- **Schodisko**: *Vlastné stupne* dá každému stupňu a podeste vlastný obrys; rohy ťahajte v pôdoryse alebo v 3D, pridávajte rohy, stupne deľte alebo odstraňujte. Výška schodiska sa naďalej delí rovnomerne.
- **Schodisko z čiar**: prednú hranu každého stupňa nakreslite ako čiaru, čiary vyberte a v ponuke pravého tlačidla zvoľte *Schodisko z týchto čiar*. Podesty potom označte vo *Vlastnostiach*.

Keď nastavenie vypnete, tvar sa znova určí podľa rozmerov prvku.

## Premeniť prvok na voľný tvar {#freeform}

Čo sa nedá opísať rozmermi, napríklad štítová stena s lomeným vrchom, rovina strechy v inej výške alebo schodisko s nepravidelnou podestou, vytvarujete ručne. Vyberte stenu, dosku, strechu, schodisko, stĺp alebo nosník a vo *Vlastnostiach* stlačte *Premeniť na voľný tvar*. Dá sa to aj pre viac vybraných prvkov naraz.

- Prvok vyzerá ako predtým. Ponechá si názov, typ, skladbu, materiál, podlažie a triedu IFC, dvere, okná a otvory aj miesto vo výkazoch a výpočtoch.
- `Tab` otvorí režim úprav. Ťahajte body, hrany a plochy telesa. V reze a pohľade idú aj hore a dole a bod sa posúva spolu s tým, ktorý je skrytý za ním.
- Pravým klikom na hranu zvolíte *Pridať bod sem*, pravým klikom na bod *Odstrániť bod*.
- Posúva sa so svojím podlažím. *Vrch sleduje* naviaže jeho vrch na vyššie podlažie: keď sa posunie, posunie sa aj vrch. Inak si teleso drží vlastnú výšku.
- **Výpočtové údaje** hovoria, čo z prvku berú výpočty. Plocha a objem sa merajú na telese. Keď hrúbka už nesedí so skladbou, zadajte hrúbku, U a vlastnú tiaž (pri stĺpe a nosníku prierez). Dovtedy výpočty berú hodnoty pôvodného prvku a upozornia na to.
- *Vrátiť pôvodný tvar* vráti tvar podľa rozmerov prvku; ručné úpravy sa tým stratia.

*Správa › Kontroly modelu › Ručne upravené prvky* vypíše aj voľné tvary a údaje, ktoré im chýbajú.

## Rozdeliť {#split}

**Rozdeliť** rozreže prvok na dva pozdĺž čiary, ktorú zvolíte, kým [Rozčleniť](divide) ho reže na rovnaké časti.

1. Vyberte, čo chcete rozrezať: steny, dosky, diely, náčrty alebo hmoty.
2. Pravým tlačidlom naň kliknite a zvoľte **Rozdeliť…** (hore v ponuke), použite *Upraviť › Rozdeliť…* alebo tlačidlo Rozdeliť vedľa Duplikovať.
3. Kliknite na pomocnú čiaru, čiaru alebo hranu, pozdĺž ktorej rezať, alebo kliknite na dva body. Pri ich výbere funguje prichytávanie. Červená priehľadná rezná rovina ukazuje, kde reže, v každom pohľade.
4. Kliknite na stranu, ktorá má zostať vybraná.

Steny sa rozrežú tam, kde ich čiara pretína rovinu. Dosky, diely nakreslené z pôdorysu a uzavreté náčrty sa rozrežú na obrysy na každej strane (rez cez obe ramená tvaru U dá tri). Otvorený náčrt sa rozreže v každom priesečníku a hmota rovinou. Rozdelenie je jeden krok späť; `Esc` ho opustí.

## Odstránenie {#delete}

`Del` odstráni vybrané. Odstráni sa aj to, čo k tomu patrí: dvere a okná steny, značky a pripojené kóty prvku. Tlačidlo *Odstrániť* vo *Vlastnostiach* ich spočíta („Odstrániť (a 2 pripojené)“). `Ctrl+Z` vráti všetko.

## Skrytie a zobrazenie {#hide-and-show}

Ak chcete niečo na chvíľu odložiť z cesty:

- `H` skryje výber, v 3D aj v 2D pohľadoch.
- `Shift+H` zobrazí iba výber.
- `Alt+H` znova zobrazí všetko.

Slúži to iba na prácu: listy a exporty stále zobrazujú všetko a skryté prvky sa vrátia po opätovnom otvorení projektu. Ak chcete veci z pohľadu vynechať natrvalo, použite [viditeľnosť](visibility).
