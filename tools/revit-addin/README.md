# Doplnok CreaBIM pre Revit: export rodín do knižnice prvkov

Rodina Revitu (`.rfa`) je uzavretý formát Autodesku; tvar každého typu rodiny
(parametre, vzorce, viditeľnosť, dutiny) vie presne vypočítať len Revit. Tento
doplnok preto nechá Revit urobiť prácu a zapíše výsledok do súboru, ktorý
CreaBIM číta (Správa › Knižnica prvkov › **Pridať objekty z Revit rodín…**).

## Inštalácia

V CreaBIM: Správa › Knižnica prvkov › **Nainštalovať doplnok do Revitu**.
Zapíše sa pre aktuálneho používateľa do
`%APPDATA%\Autodesk\Revit\Addins\<rok>\` (manifest `CreaBIM.RevitExport.addin`
a `CreaBIM\CreaBim.RevitExport.dll`). Pri prvom spustení sa Revit spýta, či
doplnok načítať: **Vždy načítať**.

Zostavenie ručne: `dotnet build -c Release -p:RevitVersion=2027`
(2024: .NET Framework 4.8, 2025–2026: .NET 8, 2027: .NET 10).

## Použitie

Revit › karta **CreaBIM** › **Export rodín pre CreaBIM** › vyberte priečinok
(aj s podpriečinkami). Pre každú rodinu vznikne
`%APPDATA%\CreaBIM\revit-export\<rodina>.creabim-revit.json` a záznam v
`export-log.txt`. Netreba mať otvorený projekt: doplnok si vytvorí pomocný
projekt (z predvolenej šablóny), ktorý nikdy neukladá.

## Formát `creabim-revit-family`, verzia 1

Jeden súbor JSON na rodinu. Dĺžky v metroch, v osiach objektu CreaBIM:
x doprava pri pohľade spredu, predok smerom −y, z hore od podlažia.

| kľúč | význam |
| --- | --- |
| `format`, `version` | `creabim-revit-family`, `1` |
| `revit`, `revitBuild`, `language`, `exported` | verzia Revitu, ktorý tvar vypočítal; čas exportu (UTC) |
| `file`, `path`, `sha256` | súbor rodiny (zdroj údajov) a jeho odtlačok |
| `family`, `category`, `categoryName` | názov rodiny, kategória (`OST_PlumbingFixtures`…) a jej názov v jazyku Revitu |
| `placement`, `hosting` | typ osadenia rodiny a hostiteľ (`none`, `wall`, `floor`, `ceiling`, `roof`, `face`) |
| `placedOn` | ako bola osadená v pomocnom projekte: `Level`, `WorkPlane`, `Wall`, `WallFace` (chrbát na stene v y = 0), `Floor`, `Ceiling`, `CeilingFace` |
| `ceilingHeight` | výška podhľadu nad podlažím pri rodinách na strop |
| `typesTotal`, `typeCatalogue` | počet typov; počet typov katalógu typov (`<rodina>.txt`), ak je |
| `types[]` | typy (najviac 400) |
| `notes[]` | čo sa nepodarilo a prečo |

Typ: `name`, `manufacturer`, `model`, `url`, `description`, `typeComments`,
`typeMark`, `omniClass`, `assemblyCode`, `ifcExportAs`, `ifcExportType`,
`turned` (rodina na stenu otočená na izbovú stranu), `parameters[]` (každý
parameter typu aj inštancie: `name`, `value` ako ho ukazuje Revit, `number` v
jednotkách SI s `unit`, alebo `text`), `parts[]` (jedna časť na materiál:
`material`, `color` RGB, `transparency` 0–100, `vertices` x,y,z…, `triangles`
indexy po troch), `connectors[]` (`domain` DomainPiping/DomainHvac/
DomainElectrical, `system` napr. DomesticColdWater, `shape`, `diameter` alebo
`width`/`height`, `flow`, `description`, `origin`, `direction`; elektrické aj
`voltage`, `apparentLoad`, `poles`), `notes[]`.

CreaBIM z každého typu urobí objekt knižnice `kniznica/rfa-…`: zdroj =
výrobca a model z rodiny + súbor rodiny a typ; pripojenia potrubí SV, TV, K,
ÚK prívod/spiatočka ako časti `Connection <systém> DN<n>` (DN najbližšie k
priemeru pripojenia); elektrické a VZT údaje do popisu.
