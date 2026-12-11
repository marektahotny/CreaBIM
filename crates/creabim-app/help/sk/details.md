# Detaily

**Detail** je výkres jednej časti budovy vo väčšej mierke, napríklad päty steny, nadpražia okna alebo odkvapu. Je to samostatný pohľad, vyznačený rámčekom na pôdoryse alebo reze, ktorý detailuje. Kreslíte doň **detailné komponenty**: tepelnú izoláciu, fólie, oplechovania a ďalšie časti, ktoré model neobsahuje.

## Výrezy {#callouts}

1. Otvorte pôdorys alebo rez.
2. Zvoľte nástroj **Výrez** (v skupine Pohľady).
3. Vo voľbách nástroja vyberte mierku detailu: 1:2, 1:5, 1:10 alebo 1:20.
4. Kliknite na dva rohy rámčeka okolo časti, ktorú chcete detailovať.

Vznikne nový pohľad s názvom „Detail 1“, „Detail 2“ atď. a otvorí sa. Detail zobrazuje to, čo jeho nadradený pohľad, orezané na rámček a kreslené vo vlastnej mierke. Na nadradenom pohľade má rámček krúžok s číslom detailu. Číslo je prvé slovo názvu detailu, ktoré obsahuje číslicu: „Detail 3 Odkvap“ zobrazí 3. Ak pohľad premenujete, krúžok sa zmení s ním.

![Rez C-C základného domu s rámčekmi jeho troch detailov](img/details.jpg)

Detaily sú v prehliadači projektu vo vlastnej skupine **Detaily**. Detail funguje ako ktorýkoľvek iný pohľad: môžete ho umiestniť na [list](sheets), nastaviť jeho [viditeľnosť](visibility) a [orezať](crop-boxes) ho. Ak detail odstránite, jeho rámček z nadradeného pohľadu zmizne. Ak odstránite nadradený pohľad, detail zostane a zobrazuje stále tú istú časť.

## Detailné komponenty {#detail-components}

1. Otvorte pohľad, do ktorého chcete kresliť, obvykle detail.
2. Zvoľte nástroj **Detailný komponent** (v skupine Anotácia).
3. Vo voľbách nástroja vyberte druh komponentu a jeho šírku.
4. Klikajte na jeho body. Na ukončenie kliknite znova na posledný bod alebo stlačte Enter.

Druhy sú:

- **Rohožová izolácia**: vlnovka medzi dvoma čiarami, jedna slučka na šírku po dĺžke.
- **Fólia**: hrubá čiara pre hydroizoláciu, parozábranu alebo difúznu fóliu.
- **Oplechovanie**: tenký plný pás pre plechové oplechovanie alebo okapnicu.
- **Výplň**: drevený prvok v reze, kreslený ako obdĺžnik s krížom.
- **Opakujúci sa detail**: rad prvkov so škárami medzi nimi, napríklad tehly alebo tvárnice.
- **Oblasť**: vyplnená plocha, ktorá zakryje to, čo je pod ňou, so šrafou [materiálu](materials). Uzavriete ju kliknutím na prvý bod.
- **Lomová čiara**: cikcak tam, kde výkres končí. Potrebuje dva body.

Detailný komponent patrí pohľadu, v ktorom je nakreslený, a v inom pohľade sa nezobrazuje. Detailné komponenty sú kresba, nie časti stavby: nezobrazujú sa vo výkazoch a export IFC ich vynechá. Na ich pomenovanie pridajte [poznámky](notes) s odkazovými čiarami.

## Čiary {#lines}

**Čiara**, **Súvislá čiara**, **Oblúk tromi bodmi**, **Kružnica**, **Krivka** a **Bod** na karte Anotácie kreslia obyčajné čiary v otvorenom pôdoryse, reze alebo detaile, ako Čiara v PilonDesigneri: len v tomto pohľade, nikdy v 3D, výkazoch ani IFC.

- **Čiara**: kliknite jej začiatok a koniec. Každé dve kliknutia urobia jednu čiaru.
- **Súvislá čiara**: klikajte body za sebou; Enter, dvojklik alebo pravé tlačidlo ju ukončí, klik na prvý bod ju uzavrie.
- **Oblúk tromi bodmi**: kliknite začiatok, koniec a potom bod, ktorým oblúk prechádza.
- **Kružnica**: kliknite stred, potom polomer (kliknutím alebo ho napíšte a Enter), potom kde začína a kde končí; oblúk ide tým smerom, ktorým idete myšou, medzerník ho otočí na druhú stranu. Enter (alebo kliknutie na jej začiatok) nakreslí celú kružnicu. Na nakreslenú kružnicu sa prichytávajú ďalšie body: stred, kvadranty, konce a ktorýkoľvek bod na nej. Označená ukáže svoj stred a polomer ako dočasnú kótu: kliknite hodnotu a napíšte nový polomer.
- **Krivka**: klikajte body, ktorými má prechádzať hladká krivka (chodníky, záhony, hrany terénu); ukončí sa ako súvislá čiara, klik na prvý bod ju uzavrie. Body sa dajú neskôr posunúť úchopmi.
- **Bod**: kliknite, kam patrí: malý krížik. Jeho stred sa prichytáva (ako koncový bod), takže naň možno dať kótu a kóta ide s bodom, keď ho posuniete.

Vo voľbách nástroja vyberte **typ čiary** (plná, čiarkovaná pre zakryté pod rovinou rezu, bodkočiarkovaná pre osi, dvojbodkočiarkovaná pre to, čo je nad rovinou rezu) a **pero** (0,10 / 0,15 / 0,20 / 0,50 mm na papieri). Body sa prichytávajú na konce, stredy a hrany; Shift drží pravý uhol a dĺžka napísaná počas kreslenia umiestni ďalší bod v tej vzdialenosti (Enter). Typ a pero nakreslenej čiary sú vo *Vlastnostiach*.

## Detaily v základnom dome {#the-details-in-the-starter-house}

[Základný dom](starter-house) má list **A501 Detaily**. Zobrazuje rez C-C cez južnú stenu v mierke 1:25 s tromi výrezmi v 1:10: päta steny, nadpražie a parapet okna a odkvap.
