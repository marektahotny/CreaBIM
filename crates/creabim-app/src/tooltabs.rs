//! The tools row's tabs (brief 02, 2.1): Architecture (upstream's Model),
//! the building services' disciplines, Annotate, View and Manage each show
//! their own tools and commands, icons only, while Select and Align stay at
//! the left on every tab. A tool picked by its key shows its
//! tab. A tool can be on two tabs where it belongs to both: the callout.

use crate::planview::Tool;

/// One button of a tab.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry {
    Tool(Tool),
    /// A command of the menus, by its action id.
    Act {
        id: &'static str,
        label: &'static str,
        icon: &'static str,
        hint: &'static str,
    },
    /// A short menu of commands (see [`menu`]).
    Menu {
        key: &'static str,
        label: &'static str,
        icon: &'static str,
        hint: &'static str,
    },
    /// A divider between groups.
    Sep,
}

/// The first is called Model upstream; this fork names it after its
/// discipline, and puts the building services' disciplines beside it.
pub const TABS: [&str; 11] = [
    "Architecture",
    "Cadastre",
    "Plumbing and gas",
    "Heating",
    "HVAC",
    "Medical gases",
    "Electrical installation",
    "Structural design",
    "Annotate",
    "View",
    "Manage",
];

/// The tab where annotating starts; the ones before it are disciplines.
pub const ANNOTATE: usize = 8;

/// The Statika tab (George 2026-11-26).
pub const STRUCTURAL: usize = 7;

/// On every tab, before it.
pub const ALWAYS: [Tool; 2] = [Tool::Select, Tool::Align];

/// What tab `tab` holds. Every building services tab can cut its own
/// sections and elevations (George 2026-11-27: "vo VZT rezy"), drawn as
/// the plan they start from is (the trade's ducts over the blind
/// building).
pub fn entries(tab: usize) -> Vec<Entry> {
    let mut v = tab_entries(tab);
    if (2..=6).contains(&tab) {
        v.extend([
            Entry::Sep,
            Entry::Tool(Tool::Section),
            Entry::Tool(Tool::Elevation),
        ]);
    }
    v
}

fn tab_entries(tab: usize) -> Vec<Entry> {
    use Entry::{Sep, Tool as T};
    let act = |id, label, icon, hint| Entry::Act {
        id,
        label,
        icon,
        hint,
    };
    match tab {
        0 => vec![
            T(Tool::Wall),
            act(
                "tool.curtain",
                "Curtain wall",
                "curtain-wall",
                "The Wall tool drawing a curtain wall type: mullions and glass on a grid",
            ),
            T(Tool::Door),
            T(Tool::Window),
            T(Tool::Opening),
            T(Tool::Niche),
            act(
                "joinery:edit",
                "Window and door editor",
                "layout-grid",
                "Split the selected window or door by mullions and transoms and set how each field opens",
            ),
            Sep,
            T(Tool::Slab),
            T(Tool::Shaft),
            Entry::Menu {
                key: "tab:roof",
                label: "Roof",
                icon: "roof",
                hint: "The roof, and its sheet metal under it: gutter, downpipe, parapet capping, chimney flashing and roof outlet",
            },
            T(Tool::Stair),
            T(Tool::Railing),
            act(
                "railing:check",
                "Check railings",
                "problem",
                "Railings and window sills against STN 74 3305: where a railing is needed, how high, the gaps in its infill, the windows whose sill is too low over a fall",
            ),
            act(
                "fire:check",
                "Fire safety check",
                "flame",
                "One list of what the model fails in fire safety, what data it lacks and which norm is missing: the fire equipment the decree asks of the kind of building (EPS, fixed extinguishing, voice alarm), fire zones, outer walls, doors and penetrations",
            ),
            Sep,
            T(Tool::Column),
            T(Tool::Beam),
            Entry::Menu {
                key: "tab:footing",
                label: "Footing",
                icon: "footing",
                hint: "Foundations: a strip footing under walls, a pad footing or a bored pile under columns (on their axis) or on its own",
            },
            Sep,
            T(Tool::Object),
            act(
                "catalogue",
                "Catalogue",
                "sofa",
                "Furniture and fixtures to place, and your own from Blender, FreeCAD or glTF",
            ),
            Sep,
            T(Tool::Mass),
            T(Tool::Extrusion),
            T(Tool::Sweep),
            T(Tool::Void),
            T(Tool::Chimney),
            T(Tool::Sketch),
            Sep,
            T(Tool::Room),
            T(Tool::RoomSeparator),
            T(Tool::Tiling),
            T(Tool::Ceiling),
            Sep,
            T(Tool::Terrain),
            T(Tool::Paving),
            T(Tool::Planting),
        ],
        1 => vec![
            act(
                "discipline:cadastre",
                "Cadastre and site",
                "landmark",
                "Cadastral map, orthophoto and terrain in S-JTSK: the standards and the tools coming",
            ),
            act(
                "project.info",
                "Project information",
                "info",
                "Site, address, latitude and longitude, and the project's codes (STN or ČSN)",
            ),
            act(
                "view.reference",
                "Map underlay",
                "underlay",
                "Trace over a map or a picture: shown faintly under this view (Alt+F2 hides it)",
            ),
            act(
                "map:open",
                "Map underlays",
                "globe",
                "The map site in a window (Pilon Map Downloader): pick the area, and the cadastre, orthophoto and terrain come into the plan, the project placed in S-JTSK",
            ),
            act(
                "map:zip",
                "Map package",
                "map",
                "A ZIP from Pilon Map Downloader: the cadastre and site plan, the orthophoto under it, the terrain, and where the project lies in S-JTSK and above sea level",
            ),
            act(
                "catalogue.cat:site",
                "Site and connections",
                "box",
                "The water meter shaft with its assembly, Wavin Tegra 425 and 600 inspection chambers, the electricity meter pillar and the gas meter box, from the catalogue",
            ),
            act(
                "site:soakaway",
                "Soakaway",
                "droplets",
                "A rainwater soakaway of DRENBLOK blocks in 1 to 5 layers with its filter shaft and overflow, sized after DWA-A 138 from the connected area, the ground's permeability and the rain series",
            ),
            act(
                "site:retention",
                "Retention tank",
                "droplet",
                "A rainwater retention tank of DRENBLOK blocks wrapped in foil (EKODREN RN), its filter shaft ahead and a throttled outlet to the recipient, sized after DWA-A 117 from the connected area, the allowed outflow and the rain series; with its parts list",
            ),
            act(
                "site:network",
                "Utility network",
                "spline",
                "Draw a utility network in the site plan: water, sewers, gas, power, lighting, telecom, heating, drainage. Colour, line type, DXF layer and code by its kind; proposed heavy, existing thin, cancelled crossed; set in Properties",
            ),
            act(
                "site:place",
                "Place the building",
                "move",
                "Lays the site under the building: click a side of the place drawn on the map near its corner, then the building's matching side near its corner. The map, terrain and what was drawn on them move and turn as one; the building and the floor plans stay as drawn",
            ),
            act(
                "site:exact",
                "Place the building exactly",
                "ruler",
                "Sets the building on the plot by typed distances: from the side boundary its side runs along, and from the rear boundary (askew too) at the nearest corner. The map moves under the building; the building and the floor plans stay as drawn",
            ),
            act(
                "site:reset",
                "Reset the coordinates",
                "refresh-cw",
                "Puts the map back where it came down: every drawing in S-JTSK straight on its own coordinates, the project's S-JTSK origin at ±0,000, the orthophoto, terrain and what was drawn on the map with them. The building stays; Ctrl+Z undoes it",
            ),
            act(
                "site:symbols",
                "Site symbols and networks",
                "map-pin",
                "The site plan's networks (6.152–6.732, 8.021) and point symbols (hydrant, valve, manhole, gully, overflow, gas sniffer, outdoor lamps 6.120–6.580, the entrances to the building and the plot) after the map symbol tables. What is placed goes into the site plan's legend",
            ),
            act(
                "site:legend",
                "Site plan legend",
                "file-text",
                "The site plan's legend: what the site plan shows (the building, the roof's outline, the map's parcels, buildings and contours, paving, planting, spot heights, S-JTSK coordinates, the networks and symbols), each as drawn. Made and laid on the site plan's sheet if missing",
            ),
            act(
                "site:coords",
                "S-JTSK coordinates",
                "crosshair",
                "A coordinate mark: click a point (a plot's corner, a cadastre line's bend, the building's corner), then where the text goes; it writes the point's Y and X in S-JTSK, as the cadastre does",
            ),
            Sep,
            T(Tool::Terrain),
            act(
                "terrain:points",
                "Terrain from points",
                "mountain",
                "A terrain through surveyed points (XYZ, TXT, PTS, CSV; S-JTSK too): its outline round them, each a spot height",
            ),
            act(
                "earthworks:schedule",
                "Earthworks",
                "calc",
                "The schedule of earthworks: topsoil, the pit, platforms' cut and fill, trenches, back-fill and haul, with KROS codes. Draw pits and platforms with the Terrain tool",
            ),
            T(Tool::Paving),
            T(Tool::Planting),
        ],
        2 => vec![
            act(
                "discipline:water",
                "Water supply",
                "droplet",
                "Cold and hot water: the standards (STN EN 806-3, STN 73 6655) and the tools coming",
            ),
            T(Tool::Pipe),
            act(
                "calc:water",
                "Calculate water supply",
                "calc",
                "Size the cold and hot water pipes drawn to the fixtures (STN EN 806-3) and check the pressure",
            ),
            act(
                "calc:circulation",
                "Calculate circulation",
                "refresh-cw",
                "Size the hot water circulation from the heat its loops keep up (7 W/m in risers, 10 W/m along), find the pump and what each loop's balancing valve takes (STN EN 806-2)",
            ),
            act(
                "valves:auto",
                "Propose valves",
                "wrench",
                "Add the valves the pipes drawn still need: the meter assembly, shut-offs and angle valves on water (STN EN 806-2), vent heads and cleanouts on waste (STN EN 12056-2), radiator valves and shut-offs on heating, the main shut-off and cocks on gas",
            ),
            act(
                "routes:check",
                "Check routes",
                "problem",
                "Pipes and ducts through beams and lintels (a level pipe can be led under), gas nearer other pipes than 20 mm (TPH 03 2012 F.5.7), passages into another fire zone",
            ),
            act(
                "calc:fittings",
                "Fittings schedule",
                "table-2",
                "The elbows, tees, branches and reducers the pipes need where they meet, counted by system",
            ),
            act(
                "catalogue.cat:bathroom",
                "Sanitary fixtures",
                "fixtures",
                "Basins, WCs, baths and showers from the catalogue",
            ),
            act(
                "calc:fixtures",
                "Legend of fixtures",
                "file-text",
                "The sanitary fixtures placed, each type with its mark, trap and connection, as the legend of a plumbing drawing",
            ),
            act(
                "catalogue.cat:plumbing",
                "Plumbing fixtures",
                "waves",
                "Floor drains, taps and water heaters from the catalogue",
            ),
            Sep,
            act(
                "discipline:drainage",
                "Drainage",
                "droplets",
                "Waste and soil pipes: the standards (STN EN 12056-2, STN 73 6760) and the tools coming",
            ),
            act(
                "pipe:K",
                "Drain pipe",
                "pipe-fall",
                "The Pipe tool in foul drainage: PP-HT DN 100 falling 2 %",
            ),
            act(
                "calc:drain",
                "Calculate drainage",
                "calc-drain",
                "Size the waste pipes and stacks from the fixtures on them: Qww = K·√ΣDU, horizontal pipes half full on their fall, stacks by their capacity (STN EN 12056-2)",
            ),
            act(
                "pipe:D",
                "Rainwater pipe",
                "roof-flat",
                "The Pipe tool in rainwater drainage: PP-HT DN 100 falling 1 %",
            ),
            act(
                "calc:storm",
                "Calculate storm water",
                "gauge",
                "Size the rainwater stacks and drains from the roof drains on them and their areas (STN EN 12056-3)",
            ),
            Sep,
            act(
                "pipe:PV",
                "Fire water pipe",
                "git-commit-horizontal",
                "The Pipe tool in the fire main to the hose systems",
            ),
            act(
                "calc:fire",
                "Calculate fire main",
                "book-check",
                "Size the fire main for the two worst hose systems at once and find the pressure needed at the inlet (STN 92 0400)",
            ),
            Sep,
            act(
                "discipline:gas",
                "Gas installation",
                "flame",
                "Gas pipes, the main shut-off and the meter: the standards (TPP 704 01) and the tools coming",
            ),
            act(
                "pipe:ZP",
                "Gas pipe",
                "pipe-gas",
                "The Pipe tool in natural gas: HERZ GASPRESS at 2.4 m",
            ),
            act(
                "calc:gas",
                "Calculate gas",
                "calc-gas",
                "Size the gas pipes from the appliances on them: reduced flow, 100 Pa to the farthest appliance, the meter and the cabinet (TPP 704 01)",
            ),
            act(
                "bill:ZTI",
                "Bill of materials ZTI",
                "sheet",
                "The plumber's bill of materials to price it: water and drain pipes by type and size, all their fittings, valves, insulation and the sanitary ware; gas apart",
            ),
            act(
                "bill:PLY",
                "Bill of materials gas",
                "sheet-template",
                "The gas's bill of materials to price it: gas pipes by type and size, their fittings, valves and the gas appliances (a gas boiler is the heating's)",
            ),
            Sep,
            act(
                "viewmode:services",
                "Services drawing",
                "layers-2",
                "The open view for a services drawing: the building in halftone outlines, pipes, ducts and fixtures in full over it",
            ),
            act(
                "viewmode:architecture",
                "Architecture drawing",
                "pencil",
                "The open view as the architect draws it: hatches, dimensions, tags and notes",
            ),
        ],
        3 => vec![
            // each heating system's tools behind its own icon (George
            // 2026-11-28: "daj to pod ikony toho systému")
            Entry::Menu {
                key: "tab:heating.radiators",
                label: "Radiator heating",
                icon: "heater",
                hint: "Radiator heating: heating pipes, their sizing and balancing, valves, the HERZ differential pressure regulator and the radiators (STN EN 12828, STN EN 442)",
            },
            Entry::Menu {
                key: "tab:heating.floor",
                label: "Underfloor heating",
                icon: "layout-grid",
                hint: "Underfloor heating: the design of the loops, manifolds and pipes from the rooms' heat loss, edge zones, places of reduced output and holes (STN EN 1264)",
            },
            act(
                "discipline:heating.wall",
                "Wall heating",
                "columns-3",
                "Wall heating panels: the standards (STN EN 1264) and the tools coming",
            ),
            act(
                "discipline:heating.ceiling",
                "Ceiling heating",
                "rows-3",
                "Ceiling heating and cooling panels: the standards (STN EN 1264) and the tools coming",
            ),
            Sep,
            act(
                "calc:heatloss",
                "Heat loss",
                "gauge",
                "The design heat loss of every room (STN EN 12831-1): through walls, windows, floor and roof and by ventilation, and the building's total",
            ),
            // the heat source and the split heat pump's refrigerant set
            // between its units under one icon (George 2026-11-29)
            Entry::Menu {
                key: "tab:heating.source",
                label: "Heat source",
                icon: "flame",
                hint: "The heat source: a hot water cylinder, a gas boiler or a heat pump sized and placed, and the split heat pump's refrigerant set between its outdoor and indoor unit",
            },
            T(Tool::PipeSizes),
            act(
                "heat:bill",
                "Bill of materials",
                "sheet",
                "The heating's bill of materials: heat sources, manifolds and radiators, pipes by type and size with their valves and insulation (Tubolit, MIRELON), the underfloor heating's system boards, pipe and coils",
            ),
            act(
                "routes:check",
                "Check routes",
                "problem",
                "Pipes and ducts through beams and lintels (a level pipe can be led under), gas nearer other pipes than 20 mm (TPH 03 2012 F.5.7), passages into another fire zone",
            ),
            Sep,
            act(
                "calc:thermalfield",
                "Thermal field of a detail",
                "grid-lines",
                "The temperature field of a detail called out of a section (STN EN ISO 10211): the lowest inner surface temperature, fRsi and L2D, checked by STN 73 0540-2 čl. 5.3",
            ),
            act(
                "calc:condensation",
                "Condensation in a build-up",
                "droplet",
                "Water vapour in a build-up by the Glaser method: the condensation zone and the annual balance Mc, Mev by STN 73 0540-2 annex B, checked by čl. 6.1 and 6.2",
            ),
            Sep,
            act(
                "viewmode:services",
                "Services drawing",
                "layers-2",
                "The open view for a services drawing: the building in halftone outlines, pipes, ducts and fixtures in full over it",
            ),
            act(
                "viewmode:architecture",
                "Architecture drawing",
                "pencil",
                "The open view as the architect draws it: hatches, dimensions, tags and notes",
            ),
        ],
        4 => vec![
            act(
                "discipline:ventilation",
                "Ventilation",
                "wind",
                "Ducts, terminals and units: the standards (STN EN 16798-3) and the tools coming",
            ),
            act(
                "pipe:VZP",
                "Duct",
                "pipe",
                "The Pipe tool in supply air: a Spiro duct Ø160 at 2.7 m; exhaust and rectangular ducts are in the bar",
            ),
            act(
                "catalogue.cat:hvac",
                "Diffusers and fans",
                "fan",
                "Diffusers, grilles, fans and split units from the catalogue",
            ),
            Sep,
            act(
                "calc:air",
                "Air balance",
                "refresh-cw",
                "The air every room needs, supply and exhaust through its diffusers and grilles, and the flow of the air handling unit (STN EN 16798-1)",
            ),
            act(
                "calc:recuperation",
                "Heat recovery design",
                "thermometer",
                "Designs ventilation with heat recovery in one step: the ATREA DUPLEX unit, distribution boxes, flexible ducts Ø75 through the doors to a plate valve in every room, room units in the outer wall for the rooms marked so; pressure loss, transfer under the doors and the take-off VZT – recuperation with prices",
            ),
            act(
                "calc:extract",
                "Forced extraction",
                "arrow-up-to-line",
                "Own fans for bathrooms, WCs and the plant room: an extract valve in the ceiling, Spiro Ø100 through the attic, the fan (Soler & Palau TD-160/100 N SILENT or SILENT-100 CHZ) and a roof outlet; the working point from the fan's curve against the ducts, the door undercut and the bill"
            ),
            act(
                "calc:ducts",
                "Duct sizing",
                "gauge",
                "The air every duct carries, its velocity as drawn and the diameter for the velocity allowed; sets the proposed diameters on the round ducts",
            ),
            act(
                "routes:check",
                "Check routes",
                "problem",
                "Pipes and ducts through beams and lintels (a level pipe can be led under), gas nearer other pipes than 20 mm (TPH 03 2012 F.5.7), passages into another fire zone",
            ),
            act(
                "calc:cooling",
                "Cooling load",
                "sun",
                "The cooling load of every room in summer (STN 73 0548): sun through the windows by where they face, walls, roof, people and appliances, and the fan-coil that covers it",
            ),
            act(
                "bill:VZT",
                "Bill of materials VZT",
                "sheet",
                "The ventilation's bill of materials to price it: ducts by size, their fittings, insulation, diffusers, grilles, fans and units",
            ),
            Sep,
            act(
                "viewmode:services",
                "Services drawing",
                "layers-2",
                "The open view for a services drawing: the building in halftone outlines, pipes, ducts and fixtures in full over it",
            ),
            act(
                "viewmode:architecture",
                "Architecture drawing",
                "pencil",
                "The open view as the architect draws it: hatches, dimensions, tags and notes",
            ),
        ],
        5 => vec![
            act(
                "discipline:medgas",
                "Medical gases",
                "cylinder",
                "O2, medical air, vacuum, N2O and CO2: the standards (STN EN ISO 7396-1) and the tools coming",
            ),
            act(
                "pipe:O2",
                "Medical gas pipe",
                "pipe",
                "The Pipe tool in oxygen: SANHA copper; AIR, VAC, N2O and CO2 are in the bar's systems",
            ),
            act(
                "calc:medgas",
                "Calculate medical gases",
                "gauge",
                "Size the O2, AIR and VAC pipelines from their outlets by the kind of room they are in (Q1 + (n − 1)·Δ), at most 20 kPa to the worst outlet (STN EN ISO 7396-1)",
            ),
            act(
                "bill:MPL",
                "Bill of materials medical gases",
                "sheet",
                "The medical gases' bill of materials to price it: pipes by gas and size, their fittings, valves and outlets",
            ),
            act(
                "routes:check",
                "Check routes",
                "problem",
                "Pipes and ducts through beams and lintels (a level pipe can be led under), gas nearer other pipes than 20 mm (TPH 03 2012 F.5.7), passages into another fire zone",
            ),
            act(
                "med:unit",
                "Supply unit",
                "heart-pulse",
                "A wall rail NR-H3 or a ceiling bridge SM-P 5.4 made to order: its gas outlets, sockets, data and nurse call, then placed",
            ),
            act(
                "med:box",
                "Valve box",
                "columns-3",
                "A zone valve box for 1 to 4 gases made to order: flush or on the wall, the gas out on top or at the bottom, Cu 18 to 42, its valves, NIST inlet and alarm switch, then placed",
            ),
            act(
                "catalogue.cat:medical",
                "Medical units",
                "fixtures",
                "The usual wall rail and ceiling bridge from the catalogue",
            ),
            Sep,
            act(
                "viewmode:services",
                "Services drawing",
                "layers-2",
                "The open view for a services drawing: the building in halftone outlines, pipes, ducts and fixtures in full over it",
            ),
            act(
                "viewmode:architecture",
                "Architecture drawing",
                "pencil",
                "The open view as the architect draws it: hatches, dimensions, tags and notes",
            ),
        ],
        6 => vec![
            act(
                "discipline:electrical",
                "Electrical installation",
                "zap",
                "Circuits, cables, protection and lightning: the standards (STN 33 2000) and the tools coming",
            ),
            act(
                "catalogue.cat:electrical",
                "Sockets and switches",
                "plug",
                "Sockets, switches, boards and detectors from the catalogue",
            ),
            act(
                "catalogue.cat:lighting",
                "Lights",
                "lightbulb",
                "Ceiling, wall and recessed lights from the catalogue",
            ),
            Sep,
            act(
                "calc:circuits",
                "Circuits",
                "circuits",
                "The installation's circuits: devices and their power, breakers, cables, phases, RCDs, the check of each and the building's power balance; proposes circuits for devices that have none",
            ),
            act(
                "calc:circuit",
                "Circuit check",
                "calc",
                "A circuit's design current, voltage drop, protection IB ≤ In ≤ Iz and fault loop, with the smallest breaker and cable that pass (STN 33 2000-5-52)",
            ),
            act(
                "bill:ELI",
                "Bill of materials ELI",
                "sheet",
                "The electrical bill of materials to price it: devices by kind and type, cables by cross-section with their length, breakers and RCDs",
            ),
        ],
        STRUCTURAL => vec![
            Entry::Menu {
                key: "tab:ringbeams",
                label: "Ring beams",
                icon: "ring-beam",
                hint: "RC ring beams (vence) on the load-bearing core of masonry walls: on one wall, or on all load-bearing walls at once",
            },
            Entry::Menu {
                key: "tab:lintels",
                label: "Lintels",
                icon: "lintel",
                hint: "System lintels (PORFIX, Porotherm) over the openings picked, or an RC lintel cast on site",
            },
            Entry::Menu {
                key: "tab:masonry",
                label: "Masonry",
                icon: "brick-wall",
                hint: "The storey's masonry plan, RC columns in walls, and the check of how far masonry walls run between braces",
            },
            Sep,
            Entry::Menu {
                key: "tab:timber",
                label: "Timber roof",
                icon: "timber-roof",
                hint: "The timber of a roof as the structural drawing gives it: pick the member (rafter, purlin, wall plate, post, collar ties, strut…), then its section and slope, and draw it; each gets its position mark",
            },
            Entry::Menu {
                key: "tab:steel",
                label: "Steel members",
                icon: "steel-frame",
                hint: "Steel columns, level and sloped beams (IPE, HEA, HEB, UPN, hollow sections, angles) and bracing rods with a turnbuckle, with their position marks",
            },
            Sep,
            act(
                "new.schedule:32",
                "Timber list",
                "timber-list",
                "The list of timber (výkaz reziva): each position with its section, length, pieces and volume",
            ),
            act(
                "new.schedule:33",
                "Steel list",
                "steel-list",
                "The list of steel members (výpis oceľových prvkov): each position with its section, length, pieces, kg/m and mass, and the total",
            ),
            Sep,
            T(Tool::Column),
            T(Tool::Beam),
            Entry::Menu {
                key: "tab:footing",
                label: "Footing",
                icon: "footing",
                hint: "Foundations: a strip footing under walls, a pad footing or a bored pile under columns (on their axis) or on its own",
            },
            Sep,
            // the loads and checks, prepared ahead of the Eurocodes
            // (George 2026-12-03)
            Entry::Menu {
                key: "tab:statics",
                label: "Loads and checks",
                icon: "statics-loads",
                hint: "Loads of the slabs and roofs and how they run down to the walls, lintels, beams and footings; the checks of the timber roof, the lintels and the footings, prepared for the norms' values",
            },
        ],
        ANNOTATE => vec![
            T(Tool::Line),
            T(Tool::Polyline),
            T(Tool::Arc),
            T(Tool::Curve),
            Sep,
            T(Tool::Dimension),
            T(Tool::Angle),
            T(Tool::Slope),
            T(Tool::Radius),
            T(Tool::Diameter),
            T(Tool::ArcLength),
            T(Tool::SpotLevel),
            Sep,
            T(Tool::Tag),
            act(
                "tag.all",
                "Tag all",
                "tags",
                "Tag every door, window, fixture and room in the view that has no tag yet (Shift+T)",
            ),
            T(Tool::Note),
            T(Tool::PipeSizes),
            T(Tool::Text),
            Sep,
            T(Tool::Detail),
            T(Tool::Callout),
            Sep,
            act(
                "styles",
                "Annotation styles",
                "anno-styles",
                "Named styles for dimensions, notes and tags: text, ends, tag shape, colour",
            ),
            act(
                "marks",
                "Mark numbering",
                "hash",
                "How doors, windows and other elements are numbered; renumber, and check for marks used twice",
            ),
            Sep,
            act(
                "viewmode:services",
                "Services drawing",
                "layers-2",
                "The open view for a services drawing: the building in halftone outlines, pipes, ducts and fixtures in full over it",
            ),
            act(
                "viewmode:architecture",
                "Architecture drawing",
                "pencil",
                "The open view as the architect draws it: hatches, dimensions, tags and notes",
            ),
        ],
        9 => vec![
            // levels are what plans are cut from, so they sit with the
            // views that come from them (MU20)
            T(Tool::Level),
            T(Tool::Section),
            T(Tool::Elevation),
            T(Tool::Callout),
            Sep,
            act(
                "crop.add",
                "Crop box",
                "crop-box",
                "Add a crop box to the 3D view: it crops everything outside it",
            ),
            act(
                "view.reference",
                "Reference",
                "underlay",
                "Trace over another view, a picture or a DXF drawing: shown faintly under this view (Alt+F2 hides it)",
            ),
            act(
                "viewmode:architecture",
                "Architecture drawing",
                "pencil",
                "The open view as the architect draws it: hatches, dimensions, tags and notes",
            ),
            act(
                "viewmode:blind",
                "Blind drawing",
                "square-dashed",
                "The open view in outlines only: no dimensions, tags, notes, room names or wall fills, to hand to the other professions",
            ),
            act(
                "viewmode:services",
                "Services drawing",
                "layers-2",
                "The open view for a services drawing: the building in halftone outlines, pipes, ducts and fixtures in full over it",
            ),
            act("new.sheet", "New sheet", "file-text", "A new drawing sheet"),
            Entry::Menu {
                key: "tab:schedules",
                label: "New schedule",
                icon: "table-2",
                hint: "A schedule of doors, windows, walls, rooms and more",
            },
            Sep,
            act(
                "graphicstyles",
                "Graphic styles",
                "align-left",
                "Style packs: pens by scale, object styles, hatch patterns and view templates",
            ),
            act(
                "templates",
                "Sheet templates",
                "sheet-template",
                "Title blocks for sheets",
            ),
        ],
        _ => vec![
            // the Levels manager is project set-up; the Level tool, which
            // makes a level view, is on the View tab (MU21)
            act(
                "levels",
                "Levels",
                "level",
                "Add, duplicate, rename, move and delete levels",
            ),
            T(Tool::Grid),
            T(Tool::Guide),
            Sep,
            act(
                "project.info",
                "Project information",
                "info",
                "Name, client, address, site and building: they fill the title blocks and the IFC export",
            ),
            act(
                "norms:tables",
                "Norm tables",
                "book-open",
                "The tables of the norms (fire safety, heat loss, cooling, climate, railings, stairs) in one place: read a folder of table files at once, see which tables each check needs and which are missing, read it again when they change",
            ),

            act(
                "types.browser",
                "Types",
                "element-types",
                "Wall, curtain wall, door, window, slab, roof, column, beam and object types",
            ),
            act(
                "profiles.browser",
                "Profiles",
                "profile",
                "The profile library: presets and the project's own, for sweeps",
            ),
            act(
                "mat.browser",
                "Materials",
                "palette",
                "Add, edit, delete and assign the project's materials",
            ),
            act(
                "graphicstyles",
                "Style packs",
                "align-left",
                "Pens by scale, object styles, hatch patterns and view templates",
            ),
            act(
                "units",
                "Project units",
                "units",
                "Metric or imperial: how lengths are shown and typed",
            ),
            act(
                "cleanup.stacked",
                "Copies on originals",
                "copy",
                "Find and remove elements sitting exactly on a copy of themselves (left by a Duplicate that never moved)",
            ),
            act(
                "cleanup.overlap",
                "Overlapping walls",
                "walls-overlap",
                "Find walls running along each other and overlapping: the plan merges them, but in 3D they stay two solids. Merge keeps one wall covering both",
            ),
            Sep,
            Entry::Menu {
                key: "tab:ifc",
                label: "IFC",
                icon: "upload",
                hint: "Open an IFC file, or export this project as IFC4 or IFC5",
            },
        ],
    }
}

/// The tools behind the Roof button's menu: the roof, then its sheet
/// metal (klampiarske výrobky), one button for them all.
pub const ROOF_TOOLS: [Tool; 6] = [
    Tool::Roof,
    Tool::Gutter,
    Tool::Downpipe,
    Tool::Capping,
    Tool::ChimneyFlashing,
    Tool::RoofOutlet,
];

/// The tools a tab's menu button `key` stands for: it is lit while one of
/// them is the tool.
pub fn menu_tools(key: &str) -> &'static [Tool] {
    match key {
        "tab:roof" => &ROOF_TOOLS,
        "tab:footing" => &[Tool::Footing],
        "tab:heating.floor" => &[Tool::UfhZone],
        _ => &[],
    }
}

/// Does tab `tab` show `tool`?
pub fn holds(tab: usize, tool: Tool) -> bool {
    // the Footing tool is behind its menu of kinds, the roof's behind its
    let menu = |key: &str| {
        entries(tab)
            .iter()
            .any(|e| matches!(e, Entry::Menu { key: k, .. } if *k == key))
    };
    ALWAYS.contains(&tool)
        || entries(tab).contains(&Entry::Tool(tool))
        || (tool == Tool::Footing && menu("tab:footing"))
        || (ROOF_TOOLS.contains(&tool) && menu("tab:roof"))
        // the zone tool behind the underfloor heating's menu
        || (tool == Tool::UfhZone && menu("tab:heating.floor"))
}

/// The first tab that shows `tool`.
pub fn home_of(tool: Tool) -> usize {
    // the services tabs only borrow them
    if matches!(tool, Tool::Section | Tool::Elevation) {
        return ANNOTATE + 1;
    }
    (0..TABS.len()).find(|t| holds(*t, tool)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services_tabs_cut_sections() {
        for tab in 2..=6 {
            assert!(holds(tab, Tool::Section) && holds(tab, Tool::Elevation));
        }
        assert_eq!(home_of(Tool::Elevation), ANNOTATE + 1);
    }

    #[test]
    fn no_two_buttons_on_a_tab_share_an_icon() {
        // A5-1: two buttons that look the same read as one
        for (tab, tab_name) in TABS.iter().enumerate() {
            let mut seen: Vec<(&str, String)> = vec![];
            for e in entries(tab) {
                let (icon, name) = match e {
                    Entry::Tool(t) => (crate::app::shell::tool_icon(t), t.label().to_string()),
                    Entry::Act { icon, label, .. } | Entry::Menu { icon, label, .. } => {
                        (icon, label.to_string())
                    }
                    Entry::Sep => continue,
                };
                // an icon icons.js lacks draws as an empty button
                assert!(
                    include_str!("../ui/icons.js").contains(&format!("\"{icon}\":")),
                    "{tab_name}: {name} names {icon}, which icons.js lacks"
                );
                if let Some((_, other)) = seen.iter().find(|(i, _)| *i == icon) {
                    panic!("{tab_name}: {name} and {other} both use the {icon} icon");
                }
                seen.push((icon, name));
            }
        }
    }

    #[test]
    fn every_tool_is_on_a_tab() {
        for t in Tool::ALL {
            assert!(
                (0..TABS.len()).any(|tab| holds(tab, t)),
                "{} is on no tab",
                t.label()
            );
        }
        assert_eq!(home_of(Tool::Wall), 0);
        assert_eq!(home_of(Tool::Dimension), ANNOTATE);
        assert_eq!(home_of(Tool::Section), ANNOTATE + 1);
        assert_eq!(home_of(Tool::Grid), ANNOTATE + 2);
        // the terrain tools are on Cadastre too, but at home in Architecture
        assert_eq!(home_of(Tool::Terrain), 0);
        assert!(holds(1, Tool::Terrain));
        // the callout is on both of its tabs
        assert!(holds(ANNOTATE, Tool::Callout) && holds(ANNOTATE + 1, Tool::Callout));
        // Select is on every one
        assert!((0..TABS.len()).all(|t| holds(t, Tool::Select)));
    }
}
