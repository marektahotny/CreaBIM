# creabim-rfa – čítanie rodín Revitu bez Revitu

Malý pomocný program, ktorý CreaBIM nesie vedľa `creabim-app.exe`.
Knižnica prvkov › „Pridať objekty z Revit rodín…“ ho spustí pre každý
vybraný súbor `.rfa` (ako samostatný proces, s časovým limitom) a výsledok
prevedie na objekty knižnice (`crates/creabim-ifc/src/import/rfa.rs`).

    creabim-rfa <rodina.rfa> <vystup.json>     (exit 0 hotovo, 1 použitie, 2 neprečítané)

Výstup (formát `creabim-rfa-read`, verzia 1):

- `scene` – tvar rodiny v type, v ktorom bola uložená (metre), ako ho dá RvtIO;
- `familyTypes` – všetky typy s parametrami; pre ostatné typy tvar alebo dôvod,
  prečo ho RvtIO nevypočíta (`Refusal`);
- `partAtom` – XML, ktoré Revit zapisuje do každej rodiny (kategória, parametre
  typov s jednotkami).

Typ, ktorého tvar RvtIO nevypočíta, dostane tvar uloženého typu len vtedy, keď má
všetky dĺžky a uhly (podľa PartAtom) rovnaké; inak sa vynechá s poznámkou.
Pripojenia potrubí sa zo súboru zatiaľ nečítajú: zadávajú sa v okne importu.

Zostavenie (CI, úloha Windows app build):

    dotnet publish -c Release -r win-x64 -o publish

Používa [RvtIO](https://www.nuget.org/packages/RvtIO.Scene) (MIT) a OpenMcdf (MPL-2.0).
