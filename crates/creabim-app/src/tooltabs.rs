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
pub const ALWAYS: [Tool; 3] = [Tool::Select, Tool::Align, Tool::Trim];

/// What tab `tab` holds. Every tool and command is on one tab only
/// (George 2026-12-03: "nechcem nikde zdvojené nástroje"): sections and
/// elevations are cut from the View tab for every trade, drawn as the plan
/// they start from is (the trade's ducts over the blind building).
pub fn entries(tab: usize) -> Vec<Entry> {
    tab_entries(tab)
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
            act(
                "drywall:systems",
                "Drywall systems (Rigips)",
                "drywall-systems",
                "Partitions, lining and shaft walls of the Rigips SK Selektor: pick one by fire resistance, sound insulation, height, thickness, boards, damp rooms or X-ray shielding (mm Pb at kV), then add it as an assembly and wall type or give it to the selected walls",
            ),
            T(Tool::Door),
            T(Tool::Window),
            T(Tool::Opening),
            T(Tool::Niche),
            // also under Statika › Lintels: George 2026-12-09 "aj v
            // architektúre ho potrebujem mať a kresliť"
            act(
                "masonry:rc-lintel-free",
                "RC lintel between supports",
                "lintel-free",
                "An RC lintel cast on site between two supports (a column and a wall, two walls, two columns): click the face of one, then the other; it rests on each and is checked, reinforced and drawn as the other RC lintels",
            ),
            act(
                "joinery:edit",
                "Window and door editor",
                "window-editor",
                "Split the selected window or door by mullions and transoms and set how each field opens",
            ),
            Sep,
            T(Tool::Slab),
            T(Tool::RetainingWall),
            T(Tool::Shaft),
            Entry::Menu {
                key: "tab:roof",
                label: "Roof",
                icon: "roof",
                hint: "The roof, and its sheet metal under it: gutter, downpipe, parapet capping, chimney flashing and roof outlet",
            },
            T(Tool::Stair),
            T(Tool::Ramp),
            T(Tool::Railing),
            T(Tool::Lift),
            T(Tool::Escalator),
            act(
                "railing:check",
                "Check railings",
                "railing-check",
                "Railings and window sills against STN 74 3305: where a railing is needed, how high, the gaps in its infill, the windows whose sill is too low over a fall",
            ),
            act(
                "fire:check",
                "Fire safety check",
                "fire-check",
                "One list of what the model fails in fire safety, what data it lacks and which norm is missing: the fire equipment the decree asks of the kind of building (EPS, fixed extinguishing, voice alarm), fire zones, outer walls, doors and penetrations",
            ),
            act(
                "catalogue.cat:fire",
                "Fire extinguishers and hose reels",
                "fire-extinguisher",
                "Portable fire extinguishers, hose reels and wall hydrants of real makers' data sheets, with their ratings and sizes and the plan symbols of fire protection; the fire safety check counts their fire units, how far the hoses reach and how high they hang",
            ),
            Sep,
            T(Tool::Object),
            act(
                "catalogue",
                "Catalogue",
                "sofa",
                "Furniture and fixtures to place, and your own from Blender, FreeCAD or glTF",
            ),
            act(
                "catalogue.cat:hospital",
                "Hospital equipment",
                "hospital-bed",
                "Hospital beds, stretchers, CT and MRI scanners, X-ray, operating theatre, intensive care, newborn, dialysis and sterilisation equipment in real makers' sizes, from the catalogue",
            ),
            Sep,
            T(Tool::Mass),
            T(Tool::Extrusion),
            T(Tool::Sweep),
            T(Tool::Void),
            T(Tool::Chimney),
            act(
                "chimney:check",
                "Check chimney heights",
                "chimney-check",
                "Every chimney's outlet against vyhl. 248/2023 príl. 9: at least 4 m (gas) or 6 m (solid, liquid fuel) above the terrain, 0,6 m above where it leaves a roof steeper than 20°, over a flat roof 1,0 m above the roof or its parapet and above a nearby superstructure",
            ),
            T(Tool::Sketch),
            Sep,
            T(Tool::Room),
            T(Tool::RoomSeparator),
            T(Tool::Tiling),
            T(Tool::Ceiling),
        ],
        // the site: the maps and where the building sits on them, the
        // ground, the networks, the rainwater, the legend (each tool once,
        // George 2026-12-03: "nechcem nikde zdvojené nástroje")
        1 => vec![
            act(
                "site:plan",
                "Site plan drawing",
                "map",
                "The site plan and its sheet with the legend, area data and identification: made if missing, then opened. Works before any wall is drawn",
            ),
            Sep,
            Entry::Menu {
                key: "tab:site.maps",
                label: "Map underlays",
                icon: "globe",
                hint: "The cadastral map, orthophoto and terrain in S-JTSK: from the map site, from a Map Downloader ZIP or from surveyed points",
            },
            Entry::Menu {
                key: "tab:site.place",
                label: "Placing the building",
                icon: "place-building",
                hint: "Lay the map under the building by a side and a corner, by any point of the building (a column), by typed distances from the boundaries, or put it back on its own coordinates",
            },
            act(
                "site:coords",
                "S-JTSK coordinates",
                "coord-mark",
                "A coordinate mark: click a point (a plot's corner, a cadastre line's bend, the building's corner), then where the text goes; it writes the point's Y and X in S-JTSK, as the cadastre does",
            ),
            Sep,
            T(Tool::Terrain),
            // the earthworks in the order they are done (George 2026-12-31)
            Entry::Menu {
                key: "tab:site.earthworks",
                label: "Earthworks",
                icon: "earthworks",
                hint: "In the order they are done: 1. the building pit, which only digs; 2. levelling the ground, which fills round the house and under its floor in layers; 3. the schedule with the volumes",
            },
            act(
                "site:existing",
                "Existing building on the plot",
                "existing-building",
                "Outline a building that already stands on the plot: a heavy outline in the site plan and its legend, counted in the built-up area and its index",
            ),
            act(
                "site:neighbour",
                "Existing building next door",
                "neighbour-building",
                "Outline a neighbour's building: a thin outline with a light hatch in the site plan and its legend, counted nowhere",
            ),
            T(Tool::Paving),
            T(Tool::Fence),
            T(Tool::Gate),
            T(Tool::Planting),
            Sep,
            act(
                "site:network",
                "Utility network",
                "utility-line",
                "Draw a utility network in the site plan: water, sewers, gas, power, lighting, telecom, heating, drainage. Colour, line type, DXF layer and code by its kind; proposed heavy, existing thin, cancelled crossed; set in Properties",
            ),
            act(
                "site:surface",
                "Kind of surface",
                "ground-surface",
                "Outline what the ground is (asphalt road, footpath, green strip, ditch, paved area…) in the site plan. Not printed: the long profiles of the water and sewer connections split their rows by it",
            ),
            act(
                "site:road",
                "Road",
                "road-axis",
                "Lay a road along its axis: its lanes and edge strips (draft STN 73 6110, tab. 43: MOK 3,75 m), a radius at each bend (tab. 15), widened on the inside of each curve (tab. 50, TP 73 6110 tab. 30), kerbs (tab. 59) and a build-up by load (TP 01/2014). A paved area of the site: printed, in sections and the take-off; the fire safety check counts it as an access road (decree 94/2004 § 82)",
            ),
            act(
                "site:footpath",
                "Footpath",
                "footpath",
                "Lay a footpath along its axis: at least 1,50 m wide (draft STN 73 6110, 11.3.3), shared with cyclists 2,50 m (tab. 52), kerbs 0,08 to 0,15 m (11.3.6) and a build-up by load (TP 01/2014 lists G, H, I)",
            ),
            act(
                "site:turning",
                "Turning area",
                "turning-area",
                "Lay a turning area at the end of a dead-end road as the draft STN 73 6110 (14.1) draws it: figure 34, 35, 36 or 38, with its free zone of 1,00 m and its dimensions. Printed; the fire safety check counts it at the end of an access road (decree 94/2004 § 82 (5))",
            ),
            act(
                "catalogue.cat:site",
                "Shafts and connections",
                "site-catalogue",
                "The water meter shaft with its assembly, Wavin Tegra 425 and 600 inspection chambers, the electricity meter pillar and the gas meter box, from the catalogue",
            ),
            act(
                "site:cesspit",
                "Cesspit Klartec",
                "cesspit",
                "A watertight accumulation tank (cesspit) KLARTEC KL AN 0,75 to 33 m³: pick its size from the maker's list, then place it like the water meter shaft. Drawn in the site plan (walls dashed, cover solid) and in the plumbing foundation plan, its inlet ready for the sewer pipe",
            ),
            act(
                "site:symbols",
                "Site symbols",
                "map-pin",
                "The site plan's networks (6.152–6.732, 8.021) and point symbols (hydrant, valve, manhole, gully, overflow, gas sniffer, outdoor lamps 6.120–6.580, the entrances to the building and the plot) after the map symbol tables. What is placed goes into the site plan's legend",
            ),
            Entry::Menu {
                key: "tab:site.rain",
                label: "Rainwater on the plot",
                icon: "rain-soak",
                hint: "A soakaway (DWA-A 138) or a retention tank (DWA-A 117) of DRENBLOK blocks, sized from the connected area and the rain series, or a drilled soakaway well",
            },
            Sep,
            act(
                "site:legend",
                "Site plan legend",
                "legend",
                "The site plan's legend: what the site plan shows (the building, the roof's outline, the map's parcels, buildings and contours, paving, planting, spot heights, S-JTSK coordinates, the networks and symbols), each as drawn. Made and laid on the site plan's sheet if missing",
            ),
            act(
                "discipline:cadastre",
                "Standards: cadastre and site",
                "book-open",
                "Cadastral map, orthophoto and terrain in S-JTSK: the standards and the tools coming",
            ),
        ],
        // TZB: the Pipe tool and what every trade's pipes share (valves,
        // fittings, the check of the routes) once, then each system's
        // own tools behind its icon (George 2026-11-28)
        2 => vec![
            T(Tool::Pipe),
            act(
                "valves:auto",
                "Propose valves",
                "valve-auto",
                "Add the valves the pipes drawn still need, in every trade: the meter assembly, shut-offs and angle valves on water (STN EN 806-2), vent heads and cleanouts on waste (STN EN 12056-2), radiator valves, shut-offs, air vents and drain cocks on heating (STN EN 12828), the main shut-off and cocks on gas",
            ),
            act(
                "calc:fittings",
                "Fittings schedule",
                "fittings",
                "The elbows, tees, branches and reducers the pipes of every trade need where they meet, counted by system",
            ),
            act(
                "routes:check",
                "Check routes",
                "route-check",
                "Pipes and ducts of every trade through beams and lintels (a level pipe can be led under), gas nearer other pipes than 20 mm (TPH 03 2012 F.5.7), passages into another fire zone",
            ),
            Sep,
            Entry::Menu {
                key: "tab:zti.water",
                label: "Water supply",
                icon: "water-tap",
                hint: "Cold and hot water and its circulation: draw the pipes, size them (STN EN 806-3, STN 73 6655) and the circulation (STN EN 806-2)",
            },
            Entry::Menu {
                key: "tab:zti.drain",
                label: "Drainage",
                icon: "sewer",
                hint: "Foul and rainwater drainage: draw the pipes and size them (STN EN 12056-2, STN EN 12056-3, STN 73 6760)",
            },
            Entry::Menu {
                key: "tab:zti.fire",
                label: "Fire water",
                icon: "fire-hose",
                hint: "The fire main to the hose systems: draw it and size it for the two worst hose systems at once (STN 92 0400)",
            },
            Entry::Menu {
                key: "tab:zti.gas",
                label: "Gas installation",
                icon: "flame",
                hint: "Gas pipes, the main shut-off and the meter: draw them, size them (TPP 704 01) and the gas's bill of materials",
            },
            Sep,
            Entry::Menu {
                key: "tab:zti.fixtures",
                label: "Sanitary fixtures",
                icon: "washbasin",
                hint: "Basins, WCs, baths, showers, floor drains, taps and water heaters from the catalogue, and the legend of the fixtures placed",
            },
            act(
                "zti:site",
                "Site plan ZTI",
                "zti-site",
                "The plumbing's site plan (gas with it) and its sheet: the architect's site plan without its dimensions, to dimension by hand, with a legend of the public networks, the connections, the pipes on the plot and the shafts, gas cabinet and soakaways on them. Made if missing, then opened",
            ),
            act(
                "bill:ZTI",
                "Bill of materials ZTI",
                "bill",
                "The plumber's bill of materials to price it: water and drain pipes by type and size, all their fittings, valves, insulation and the sanitary ware; gas apart",
            ),
        ],
        3 => vec![
            // each heating system's tools behind its own icon (George
            // 2026-11-28: "daj to pod ikony toho systému")
            Entry::Menu {
                key: "tab:heating.radiators",
                label: "Radiator heating",
                icon: "heater",
                hint: "Radiator heating: heating pipes, their sizing and balancing, the HERZ differential pressure regulator and the radiators (STN EN 12828, STN EN 442)",
            },
            Entry::Menu {
                key: "tab:heating.floor",
                label: "Underfloor heating",
                icon: "ufh",
                hint: "Underfloor heating: the design of the loops, manifolds and pipes from the rooms' heat loss, edge zones, places of reduced output and holes (STN EN 1264)",
            },
            Entry::Menu {
                key: "tab:heating.panels",
                label: "Wall and ceiling heating",
                icon: "panel-heating",
                hint: "Wall heating panels, ceiling heating and cooling panels: the standards (STN EN 1264) and the tools coming",
            },
            Sep,
            act(
                "calc:heatloss",
                "Heat loss",
                "heat-loss",
                "The design heat loss of every room (STN EN 12831-1): through walls, windows, floor and roof and by ventilation, and the building's total",
            ),
            // the heat source and the split heat pump's refrigerant set
            // between its units under one icon (George 2026-11-29)
            Entry::Menu {
                key: "tab:heating.source",
                label: "Heat source",
                icon: "heat-source",
                hint: "The heat source: a hot water cylinder, a gas boiler or a heat pump sized and placed, its expansion vessel, and the split heat pump's refrigerant set between its outdoor and indoor unit",
            },
            act(
                "heat:bill",
                "Bill of materials VYK",
                "bill",
                "The heating's bill of materials: heat sources, manifolds and radiators, pipes by type and size with their valves and insulation (Tubolit, MIRELON), the underfloor heating's system boards, pipe and coils",
            ),
            Sep,
            act(
                "calc:thermalfield",
                "Thermal field of a detail",
                "thermal-field",
                "The temperature field of a detail called out of a section (STN EN ISO 10211): the lowest inner surface temperature, fRsi and L2D, checked by STN 73 0540-2 čl. 5.3",
            ),
            act(
                "calc:condensation",
                "Condensation in a build-up",
                "condensation",
                "Water vapour in a build-up by the Glaser method: the condensation zone and the annual balance Mc, Mev by STN 73 0540-2 annex B, checked by čl. 6.1 and 6.2",
            ),
        ],
        4 => vec![
            act(
                "pipe:VZP",
                "Duct",
                "duct",
                "The Pipe tool in supply air: a Spiro duct Ø160 at 2.7 m; exhaust and rectangular ducts are in the bar",
            ),
            act(
                "catalogue.cat:hvac",
                "Diffusers, fans and heating units",
                "fan",
                "Diffusers, grilles, fans, split units, radiators and boilers from the catalogue",
            ),
            Sep,
            act(
                "calc:air",
                "Air balance",
                "air-balance",
                "The air every room needs, supply and exhaust through its diffusers and grilles, and the flow of the air handling unit (STN EN 16798-1)",
            ),
            act(
                "calc:ducts",
                "Duct sizing",
                "calc-duct",
                "The air every duct carries, its velocity as drawn and the diameter for the velocity allowed; sets the proposed diameters on the round ducts",
            ),
            act(
                "calc:recuperation",
                "Heat recovery design",
                "hrv",
                "Designs ventilation with heat recovery in one step: the ATREA DUPLEX unit, distribution boxes, flexible ducts Ø75 through the doors to a plate valve in every room, room units in the outer wall for the rooms marked so; pressure loss, transfer under the doors and the take-off VZT – recuperation with prices",
            ),
            act(
                "calc:extract",
                "Forced extraction",
                "extract-fan",
                "Own fans for bathrooms, WCs and the plant room: an extract valve in the ceiling, Spiro Ø100 through the attic, the fan (Soler & Palau TD-160/100 N SILENT or SILENT-100 CHZ) and a roof outlet; the working point from the fan's curve against the ducts, the door undercut and the bill"
            ),
            act(
                "calc:cooling",
                "Cooling load",
                "cooling",
                "The cooling load of every room in summer (STN 73 0548): sun through the windows by where they face, walls, roof, people and appliances, and the fan-coil that covers it",
            ),
            Sep,
            act(
                "bill:VZT",
                "Bill of materials VZT",
                "bill",
                "The ventilation's bill of materials to price it: ducts by size, their fittings, insulation, diffusers, grilles, fans and units",
            ),
            act(
                "discipline:ventilation",
                "Standards: ventilation",
                "book-open",
                "Ducts, terminals and units: the standards (STN EN 16798-3) and the tools coming",
            ),
        ],
        5 => vec![
            act(
                "pipe:O2",
                "Medical gas pipe",
                "medgas-pipe",
                "The Pipe tool in oxygen: SANHA copper; AIR, VAC, N2O and CO2 are in the bar's systems",
            ),
            act(
                "riser:O2",
                "Medical gas riser",
                "riser",
                "A medical gas riser, click where it stands, then type its bottom and top, from the storey's floor or from ±0,000; one piece a storey, marked where it goes through a ceiling (M1…); AIR, VAC, N2O and CO2 in the bar's systems",
            ),
            act(
                "calc:medgas",
                "Calculate medical gases",
                "calc-medgas",
                "Size the O2, AIR and VAC pipelines from their outlets by the kind of room they are in (Q1 + (n − 1)·Δ), at most 20 kPa to the worst outlet (STN EN ISO 7396-1)",
            ),
            Sep,
            act(
                "med:unit",
                "Supply unit",
                "heart-pulse",
                "A wall rail NR-H3 or a ceiling bridge SM-P 5.4 made to order: its gas outlets, sockets, data and nurse call, then placed",
            ),
            act(
                "catalogue.cat:medical",
                "Medical units",
                "medical-rail",
                "The usual wall rail and ceiling bridge from the catalogue",
            ),
            act(
                "med:box",
                "Valve box",
                "valve-box",
                "A zone valve box for 1 to 4 gases made to order: flush or on the wall, the gas out on top or at the bottom, Cu 18 to 42, its valves, NIST inlet and alarm switch, then placed",
            ),
            Sep,
            act(
                "bill:MED",
                "Bill of materials medical gases",
                "bill",
                "The medical gases' bill of materials to price it: pipes by gas and size, their fittings, valves and outlets",
            ),
            act(
                "discipline:medgas",
                "Standards: medical gases",
                "book-open",
                "O2, medical air, vacuum, N2O and CO2: the standards (STN EN ISO 7396-1) and the tools coming",
            ),
        ],
        6 => vec![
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
                "Circuits and power balance",
                "circuits",
                "The installation's circuits: devices and their power, breakers, cables, phases, RCDs, the check of each and the building's power balance; proposes circuits for devices that have none",
            ),
            act(
                "calc:circuit",
                "Check one circuit",
                "circuit-check",
                "A circuit's design current, voltage drop, protection IB ≤ In ≤ Iz and fault loop, with the smallest breaker and cable that pass (STN 33 2000-5-52)",
            ),
            Sep,
            act(
                "bill:ELI",
                "Bill of materials ELI",
                "bill",
                "The electrical bill of materials to price it: devices by kind and type, cables by cross-section with their length, breakers and RCDs",
            ),
            act(
                "discipline:electrical",
                "Standards: electrical installation",
                "book-open",
                "Circuits, cables, protection and lightning: the standards (STN 33 2000) and the tools coming",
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
                hint: "Steel columns, level and sloped beams (IPE, HEA, HEB, UPN, hollow sections, angles), bracing rods with a turnbuckle and tie rods, with their position marks",
            },
            // prefabricated roof trusses and their reactions (George
            // 2026-12-06: the makers no longer give the reactions)
            Entry::Menu {
                key: "tab:trusses",
                label: "Roof trusses",
                icon: "roof-truss",
                hint: "Prefabricated roof trusses with the bottom chord out to the roof's edge: lay them out on a roof (spacing, girder and jack trusses at a hip), draw one by hand, and their support reactions onto the walls, ring beams and lintels",
            },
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
            T(Tool::Circle),
            T(Tool::Curve),
            T(Tool::Point),
            T(Tool::Fill),
            Sep,
            T(Tool::Dimension),
            T(Tool::Angle),
            T(Tool::Slope),
            T(Tool::Radius),
            T(Tool::Diameter),
            T(Tool::ArcLength),
            T(Tool::SpotLevel),
            T(Tool::EdgeLevel),
            T(Tool::Measure),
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
        ],
        9 => vec![
            // levels are what plans are cut from, so they sit with the
            // views that come from them (MU20); sections and elevations
            // are cut here for every trade, once
            T(Tool::Level),
            T(Tool::Section),
            T(Tool::Elevation),
            T(Tool::Callout),
            Sep,
            act(
                "view.reference",
                "Underlay",
                "underlay",
                "Trace over another view, a map, a picture, a PDF or a DXF drawing: shown faintly under this view (Alt+F2 hides it)",
            ),
            // how the view is drawn (architecture, blind, a trade's,
            // coordination) is set in one place: the view's Properties,
            // "Drawing for" (George 2026-12-03: no setting twice)
            Sep,
            act("new.sheet", "New sheet", "new-sheet", "A new drawing sheet"),
            Entry::Menu {
                key: "tab:schedules",
                label: "New schedule",
                icon: "table-2",
                hint: "A schedule of doors, windows, walls, rooms and more",
            },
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
                "project.info",
                "Project information",
                "info",
                "Name, client, address, site and building, latitude and longitude, and the project's codes (STN or ČSN): they fill the title blocks and the IFC export",
            ),
            act(
                "levels",
                "Levels",
                "levels-manager",
                "Add, duplicate, rename, move and delete levels",
            ),
            T(Tool::Grid),
            T(Tool::Guide),
            Sep,
            act(
                "types.browser",
                "Types",
                "element-types",
                "Wall, curtain wall, door, window, slab, roof, column, beam and object types",
            ),
            act(
                "mat.browser",
                "Materials",
                "palette",
                "Add, edit, delete and assign the project's materials",
            ),
            act(
                "profiles.browser",
                "Profiles",
                "profile",
                "The profile library: presets and the project's own, for sweeps",
            ),
            act(
                "graphicstyles",
                "Graphic styles",
                "pen-weights",
                "Style packs: pens by scale, object styles, hatch patterns and view templates",
            ),
            // the project's units: the Units menu of the status bar, once
            act(
                "norms:tables",
                "Norm tables",
                "norm-tables",
                "The tables of the norms (fire safety, heat loss, cooling, climate, railings, stairs) in one place: read a folder of table files at once, see which tables each check needs and which are missing, read it again when they change",
            ),
            act(
                "library:elements",
                "Element library",
                "element-library",
                "The library of elements read from a folder as the program starts (types of pipe with their fittings, fixtures, furniture and devices): what was read, what replaces a built-in item, which files were left out and why",
            ),
            Sep,
            Entry::Menu {
                key: "tab:checks",
                label: "Model checks",
                icon: "model-check",
                hint: "Find what is wrong in the model: furniture in doorways, gaps and overlaps of wall layers, copies sitting on their originals, walls overlapping",
            },
            Sep,
            Entry::Menu {
                key: "tab:ifc",
                label: "IFC",
                icon: "ifc",
                hint: "Open an IFC file, or export this project as IFC4 or IFC5",
            },
        ],
    }
}

/// The tools behind the Roof button's menu: the roof, then its sheet
/// metal (klampiarske výrobky), one button for them all.
pub const ROOF_TOOLS: [Tool; 11] = [
    Tool::Roof,
    Tool::Dormer,
    Tool::Gutter,
    Tool::Downpipe,
    Tool::Soffit,
    Tool::RoofWindow,
    Tool::Rooflight,
    Tool::SunTunnel,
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
        // the existing buildings' tool behind its two buttons
        || (tool == Tool::Existing
            && entries(tab)
                .iter()
                .any(|e| matches!(e, Entry::Act { id, .. } if *id == "site:existing")))
}

/// The first tab that shows `tool`.
pub fn home_of(tool: Tool) -> usize {
    (0..TABS.len()).find(|t| holds(*t, tool)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A button's icon and what it stands for: a tool by its name, a
    /// command by its action id, a menu by its key.
    fn buttons(tab: usize) -> Vec<(&'static str, String)> {
        entries(tab)
            .into_iter()
            .filter_map(|e| match e {
                Entry::Tool(t) => Some((
                    crate::app::shell::tool_icon(t),
                    format!("tool {}", t.label()),
                )),
                Entry::Act { icon, id, .. } => Some((icon, id.to_string())),
                Entry::Menu { icon, key, .. } => Some((icon, key.to_string())),
                Entry::Sep => None,
            })
            .collect()
    }

    #[test]
    fn sections_are_cut_from_the_view_tab_only() {
        for tab in 0..TABS.len() {
            assert_eq!(holds(tab, Tool::Section), tab == ANNOTATE + 1);
        }
        assert_eq!(home_of(Tool::Elevation), ANNOTATE + 1);
    }

    #[test]
    fn every_icon_draws() {
        for (tab, tab_name) in TABS.iter().enumerate() {
            for (icon, what) in buttons(tab) {
                // an icon icons.js lacks draws as an empty button
                assert!(
                    include_str!("../ui/icons.js").contains(&format!("\"{icon}\":")),
                    "{tab_name}: {what} names {icon}, which icons.js lacks"
                );
            }
        }
    }

    /// Two buttons that look the same read as one (A5-1), on one tab or
    /// on two (George 2026-12-03: "aby som nemusel rozmýšľať, ktorý
    /// nástroj idem vybrať"). Only a family of one kind of command, the
    /// bills of materials and the standards of each trade, shares its
    /// picture on purpose: the same picture means the same kind of thing.
    #[test]
    fn an_icon_means_one_thing_in_the_whole_app() {
        let family = |id: &str| -> String {
            if id.starts_with("bill:") || id == "heat:bill" {
                "bill".into()
            } else if id.starts_with("discipline:") {
                "standards".into()
            } else {
                id.to_string()
            }
        };
        let mut seen: Vec<(&str, String, &str)> = vec![];
        for (tab, tab_name) in TABS.iter().enumerate() {
            for (icon, what) in buttons(tab) {
                if let Some((_, other, at)) = seen
                    .iter()
                    .find(|(i, w, _)| *i == icon && family(w) != family(&what))
                {
                    panic!("{tab_name}: {what} and {other} ({at}) both use the {icon} icon");
                }
                seen.push((icon, what, tab_name));
            }
        }
    }

    /// Each tool and command once (George 2026-12-03: "nechcem nikde
    /// zdvojené nástroje"): Select and Align, on every tab, are the only
    /// ones on more than one.
    #[test]
    fn no_tool_or_command_is_on_two_tabs() {
        let mut seen: Vec<(String, &str)> = vec![];
        for (tab, tab_name) in TABS.iter().enumerate() {
            for (_, what) in buttons(tab) {
                if let Some((_, at)) = seen.iter().find(|(w, _)| *w == what) {
                    panic!("{what} is on {at} and on {tab_name}");
                }
                seen.push((what, tab_name));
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
        // the site's tools are at home on the Cadastre tab
        assert_eq!(home_of(Tool::Terrain), 1);
        assert_eq!(home_of(Tool::Existing), 1);
        assert_eq!(home_of(Tool::Column), STRUCTURAL);
        // Select is on every one
        assert!((0..TABS.len()).all(|t| holds(t, Tool::Select)));
    }
}
