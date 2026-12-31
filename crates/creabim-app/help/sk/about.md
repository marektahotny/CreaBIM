# O aplikácii CreaBIM

![CreaBIM: pletiar a jeho hniezdo](img/creabim-lockup.png)

CreaBIM {version} (zostavenie {build}) je otvorený architektonický modelár postavený na BIM: jeden model pre voľný koncepčný návrh aj projekt pre stavebné povolenie, s modelovaním ako v Blenderi, živými 2D pohľadmi a natívnym IFC.

**CreaBIM vyvíja a navrhuje Regis Benoit Brice Nde Tene.** Oficiálny zdrojový kód je na [github.com/chopinregis/CreaBIM](https://github.com/chopinregis/CreaBIM).

Je to slobodný softvér pod licenciou GNU General Public License vo verzii 3 alebo novšej. Môžete ho používať na akýkoľvek účel, študovať a meniť jeho zdrojový kód a šíriť ho, so zmenami alebo bez nich, pod rovnakou licenciou.

Ikony rozhrania pochádzajú z Lucide (licencia ISC). Logo je pletiar a jeho hniezdo: pletiar, pôvodom z Kamerunu a veľkej časti Afriky, je architekt prírody a sedí vedľa upleteného hniezda, ktoré postavil, ako projektant vedľa modelu. Názov je vysádzaný písmom Nunito ExtraBold (SIL Open Font License).

## Čo ide na internet {#what-goes-to-the-internet}

CreaBIM sám od seba nič neodosiela: žiadne štatistiky, hlásenia o chybách, údaje projektu ani prihlásenie. Pripojí sa, len keď kliknete na niektorú z týchto funkcií:

- **Skontrolovať aktualizácie**: vypýta si z github.com zoznam zostavení; samotné zostavenie sa stiahne, až keď to potvrdíte. Z projektu sa nič neodošle.
- **Mapová stránka (Map Downloader)**: otvorí v okne aplikácie stránku mapy.pilondesign.eu. Stránka vie, čo na nej robíte, ako každý web; názov ani obsah projektu sa jej neposiela.
- **Pozemok z katastra** v údajoch o stavbe a **Čísla parciel z katastra**: pýtajú sa služby kataster.skgeodesy.sk a posielajú súradnice miesta, na ktoré sa pýtajú.
- **Dátový štandard (DSS)** online: stiahne sa z adresy, ktorú nastavíte.
- Odkaz na webovú stránku sa otvorí vo vašom prehliadači.

Denník a *Nahlásiť problém* zostávajú vo vašom počítači v súbore, ktorý môžete poslať sami.

## Táto príručka {#this-guide}

Stránky tejto príručky sú obyčajné súbory Markdown v priečinku `crates/creabim-app/help` zdrojového kódu, zabudované do aplikácie. Slovenské preklady sú v `crates/creabim-app/help/sk`. Našli ste niečo nejasné alebo zastarané? Zmeniť stránku je také jednoduché ako upraviť textový súbor.
