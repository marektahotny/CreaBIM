# Výťahy

## Vloženie výťahu {#place}

1. Zvoľte nástroj **Výťah** vedľa schodiska.
2. V lište vyberte druh (osobný, lôžkový, nákladný, hydraulický, domový, vákuový v okrúhlom tubuse), strany dverí a šachtu.
3. Kliknite tam, kde má byť stred šachty. **Medzerník** ho predtým otočí o štvrť otáčky.

Zastavuje na každom podlaží až po najvyššie, ktoré má steny. Stropy a strechy, ktorými prechádza, sa preň otvoria samy: šachtu netreba kresliť.

## Zastávky a medzipodesty {#stops}

*Zastávky výťahu* vo *Vlastnostiach* uvádzajú všetky podlažia, najvyššie ako prvé. Šípky sú strany kabíny tak, ako ležia v pôdoryse: na rozsvietenej sú dvere. Ak nesvieti žiadna, výťah podlažím prechádza bez zastavenia.

**Pridať medzipodestu** pridá zastávku medzi dvoma podlažiami, s dverami na vlastnej strane a s výškou nad podlahou.

## Šachta, priehlbeň a horný prejazd {#shaft}

Šachta má vlastné steny, je zasklená, alebo výťah stojí medzi nakreslenými stenami. Jej svetlé rozmery, priehlbeň a horný prejazd sú vypočítané z pohonu a kabíny orientačne: zadajte rozmery z podkladov výrobcu. *Šachta podľa kabíny* vráti vypočítaný rozmer.

Strojovňa je nad šachtou, vedľa nej pri najnižšej zastávke, alebo nie je žiadna.

## Posúdenie kabíny {#check}

Ak sú načítané tabuľky STN EN 81-20 (*Správa › Tabuľky noriem*), časť *Kabína, STN EN 81-20* vo *Vlastnostiach* porovná plochu kabíny s najväčšou pre danú nosnosť, počet osôb s tým, čo dovolí nosnosť a plocha, a priehlbeň s prahovou doskou pod kabínou. Uvedie aj to, kde treba zábradlie na streche kabíny a aké sklo potrebuje sklená kabína. Nová nosnosť alebo rozmer kabíny počet osôb prepočíta.

*Nákladný výťah s prístupom osôb* dovoľuje hydraulickému výťahu väčšiu plochu. Domové a vákuové výťahy sa neposudzujú.

## Vo výkresoch {#drawings}

Pôdorys ukazuje šachtu v reze, otvorenú v mieste dverí, kabínu s krížom a protizávažie. Dvere na medzipodeste nad rezom sú kreslené tenkou bodkočiarkovanou čiarou s dvoma bodkami. V IFC je to *IfcTransportElement* typu ELEVATOR.

> **Poznámka:** Program upozorní, keď kabína, dvere a šachta k sebe nepasujú. Posudzuje len to, čo je v časti *Kabína, STN EN 81-20*, nie celú bezpečnostnú normu.
