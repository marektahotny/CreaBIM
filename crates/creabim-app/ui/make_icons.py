"""Make icons.js from the lucide-static icons folder: make_icons.py ICONS_DIR > icons.js"""
import re, sys, json
src=sys.argv[1].rstrip('/')+'/'
names="""mouse-pointer-2 brick-wall door-open app-window layers layers-2 box scissors-line-dashed building building-2 ruler tag pen-tool slash undo-2 redo-2 move rotate-cw scaling copy-plus copy scissors clipboard-paste trash-2 eye-off focus scan-eye eye folder chevron-right chevron-down search file magnet grid-3x3 square-dashed crosshair check arrow-left layers-3 columns-2 scan sticky-note frame panel-left hash axis-3d circle-dot move-3d spline file-plus folder-open save download upload link sheet table-2 refresh-cw cuboid house map-pin layout-dashboard square-dashed-mouse-pointer git-commit-horizontal ellipsis sun moon panel-right panel-bottom maximize-2 minus diamond palette languages map file-text""".split()
# for the 3D view's buttons and the command palette
names+="""zoom-in zoom-out rotate-3d""".split()
# for the single view layout
names+="""square chevron-left""".split()
# for the annotation tools
names+="""drafting-compass radius diameter message-square-text arrow-up-right""".split()
# for the building element tools
names+="""rectangle-vertical rectangle-horizontal tent fence corner-down-right""".split()
# flipping a section or elevation round
names+="""flip-horizontal-2""".split()
# printing sheets
names+="""printer""".split()
# locking elements against moving
names+="""lock lock-open""".split()
# the Help menu and the Help panel
names+="""circle-help book-open keyboard rocket x arrow-right info""".split()
# folding the project browser's groups
names+="""chevrons-down-up chevrons-up-down""".split()
# snap markers, drawn like the markers in the views (not from Lucide)
CUSTOM={
 # the ways of drawing walls and outlines (drawways.rs); the first five and
 # the turned rectangle after Lapin BIM (MIT, (c) 2026 Ciuntuc BIM Studio)
 "way-line": '<path d="M5 18 19 6" /><circle cx="5" cy="18" r="1.5" /><circle cx="19" cy="6" r="1.5" />',
 "way-arc": '<path d="M4 17a9 9 0 0 1 16 0" /><circle cx="4" cy="17" r="1.4" /><circle cx="12" cy="12.1" r="1.4" /><circle cx="20" cy="17" r="1.4" />',
 "way-arc-centre": '<path d="M19 12a7 7 0 1 1-7-7" /><path d="M12 12h7" /><circle cx="12" cy="12" r="1.4" />',
 "way-arc-tangent": '<path d="M3 18h8" /><path d="M11 18a8 8 0 0 0 8-8" /><circle cx="11" cy="18" r="1.4" />',
 "way-arc-two-tangents": '<path d="M4 3v17h17" /><path d="M4 12a8 8 0 0 0 8 8" /><circle cx="6.3" cy="17.7" r="1.4" />',
 "way-rectangle": '<rect x="4" y="6.5" width="16" height="11" /><circle cx="4" cy="17.5" r="1.4" /><circle cx="20" cy="6.5" r="1.4" />',
 "way-turned": '<path d="M3 14 13 6l4.5 5.5-10 8z" /><circle cx="3" cy="14" r="1.4" /><circle cx="13" cy="6" r="1.4" /><circle cx="17.5" cy="11.5" r="1.4" />',
 "way-circle": '<circle cx="12" cy="12" r="8.5" /><path d="M12 12h8.5" stroke-dasharray="2 1.6" /><circle cx="12" cy="12" r="1.2" />',
 "way-ellipse": '<ellipse cx="12" cy="12" rx="9.5" ry="5.5" /><circle cx="12" cy="12" r="1.2" />',
 "way-curve": '<path d="M3 17c3-9 6-9 9-5s6 4 9-5" /><circle cx="3" cy="17" r="1.4" /><circle cx="12" cy="12" r="1.4" /><circle cx="21" cy="7" r="1.4" />',
 "way-pick-line": '<path d="M3 14 15 3" stroke-dasharray="3 2" /><path d="m11 11 9 3.5-4 1.5-1.5 4z" />',
 "way-pick-shape": '<path d="M3 15V4h13v5" stroke-dasharray="3 2" /><path d="M3 15h5" stroke-dasharray="3 2" /><path d="m11 11 9 3.5-4 1.5-1.5 4z" />',
 "way-between": '<path d="M3 5h18M3 19h18" stroke-dasharray="3 2" /><path d="M3 9.5h18v5H3z" />',
 "way-inside": '<path d="M3 3h18v18H3zM7 7h10v10H7z" /><path d="M12 9.5v5M9.5 12h5" />',
 "way-parallel": '<path d="M5 19 15 5M10 19 20 5" />',
 "way-square": '<path d="M4 19h16M12 19V5M12 15h4v4" />',
 # a riser placed by a click, its bottom and top asked (2026-12-09): the
 # pipe upright through two floor slabs
 "riser": '<path d="M10 1.5v21M14 1.5v21" /><path d="M1.5 6.5h6v3h-6zM16.5 6.5h6v3h-6zM1.5 14.5h6v3h-6zM16.5 14.5h6v3h-6z" />',
 # chimney height check (George 2026-12-12): a chimney over a roof line,
 # ticked
 "chimney-check": '<path d="M3 21V6h7v15M2 6h9M5 3.5h3" /><path d="M1 12h11" stroke-dasharray="1.5 1.2" /><circle cx="18" cy="18" r="5" /><path d="m15.7 18 1.6 1.6 3-3.2" />',
 "fire-check": '<path d="M7.5 1.5c1 3 4.5 4.5 4.5 8.5a4.5 4.5 0 0 1-9 0c0-2 1-3 2-4 .3 1.5 1 2.3 2 2.5C6.5 6 6.5 4 7.5 1.5z" /><circle cx="18" cy="18" r="5" /><path d="m15.7 18 1.6 1.6 3-3.2" />',
 "orbit-selection": '<rect x="9" y="9" width="6" height="6" stroke-dasharray="2 1.4" /><path d="M20.5 9A9 4.5 0 1 1 15 5" /><path d="m14 2.5 2 2.5-2.5 2" />',
 "axonometric": '<path d="M12 3 4 7v10l8 4 8-4V7z" /><path d="M4 7l8 4 8-4M12 11v10" /><path d="M2 21h4M18 21h4" stroke-dasharray="1.5 1.2" />',
 # CreaBIM SK tool tabs (2026-12-03): the subject drawn large, a badge at
 # the lower right for what is done with it: a calculator to size it, a
 # check to check it, a warning to find clashes
 "calc-water": '<path d="M7 1.5S2 7 2 10.5a5 5 0 0 0 10 0C12 7 7 1.5 7 1.5z" /><rect x="14" y="12" width="9" height="11" rx="1.5" /><path d="M16.2 15h4.6" /><path d="M16.5 18h.01M18.5 18h.01M20.5 18h.01M16.5 20.5h.01M18.5 20.5h.01M20.5 20.5h.01" />',
 "calc-circulation": '<path d="M2 7.5a5 5 0 0 1 8.8-3.2M12 7.5a5 5 0 0 1-8.8 3.2" /><path d="M11 1.3v3.2H7.8M3 13.7v-3.2h3.2" /><rect x="14" y="12" width="9" height="11" rx="1.5" /><path d="M16.2 15h4.6" /><path d="M16.5 18h.01M18.5 18h.01M20.5 18h.01M16.5 20.5h.01M18.5 20.5h.01M20.5 20.5h.01" />',
 "calc-storm": '<path d="M3.5 9.5a3 3 0 0 1 .6-5.9A4.5 4.5 0 0 1 12.5 5a2.3 2.3 0 0 1 .2 4.5z" /><path d="m4.5 12-1.5 3M8.5 12 7 15M12 12l-1 2" /><rect x="14" y="12" width="9" height="11" rx="1.5" /><path d="M16.2 15h4.6" /><path d="M16.5 18h.01M18.5 18h.01M20.5 18h.01M16.5 20.5h.01M18.5 20.5h.01M20.5 20.5h.01" />',
 "calc-fire": '<path d="M5 20V9a3 3 0 0 1 6 0v11" /><path d="M3.5 20h9" /><path d="M2.5 12H5M11 12h2" /><path d="M6.5 5h3" /><rect x="14" y="12" width="9" height="11" rx="1.5" /><path d="M16.2 15h4.6" /><path d="M16.5 18h.01M18.5 18h.01M20.5 18h.01M16.5 20.5h.01M18.5 20.5h.01M20.5 20.5h.01" />',
 # portable fire extinguishers and hose reels from the catalogue (George
 # 2026-12-15)
 "fire-extinguisher": '<path d="M8 21.5V11a4 4 0 0 1 8 0v10.5z" /><path d="M6.5 21.5h11" /><path d="M10 3.5h4M12 3.5V7" /><path d="M14 5h3.5l2.5 5" /><path d="M8 14h8" />',
 "calc-duct": '<path d="M1 4h13M1 10h13" /><path d="M4 2.5v9M11 2.5v9" /><rect x="14" y="12" width="9" height="11" rx="1.5" /><path d="M16.2 15h4.6" /><path d="M16.5 18h.01M18.5 18h.01M20.5 18h.01M16.5 20.5h.01M18.5 20.5h.01M20.5 20.5h.01" />',
 "calc-medgas": '<path d="M5 7.5a3 3 0 0 1 6 0V21H5z" /><path d="M8 1.5v3M6.5 2h3" /><path d="M8 11v5M5.5 13.5h5" /><rect x="14" y="12" width="9" height="11" rx="1.5" /><path d="M16.2 15h4.6" /><path d="M16.5 18h.01M18.5 18h.01M20.5 18h.01M16.5 20.5h.01M18.5 20.5h.01M20.5 20.5h.01" />',
 "radiator-size": '<path d="M2 4h11v11H2z" /><path d="M5 4v11M8 4v11M10.5 4v11" /><path d="M3 15v2M12 15v2" /><rect x="14" y="12" width="9" height="11" rx="1.5" /><path d="M16.2 15h4.6" /><path d="M16.5 18h.01M18.5 18h.01M20.5 18h.01M16.5 20.5h.01M18.5 20.5h.01M20.5 20.5h.01" />',
 "earthworks": '<path d="M1 6h5l3.5 11h5L18 6h5" /><path d="M2 9.5l2.5-2.5M2 13.5 6 9.5M18.5 13.5l4-4M20.5 15.5l2-2" /><path d="M7.5 3h9" stroke-dasharray="2 1.5" />',
 "route-check": '<rect x="5" y="2" width="5" height="14" /><path d="M1 6h14M1 11h14" /><path d="M18 12.5 12.6 22h10.8z" /><path d="M18 16v2.6M18 20.4h.01" />',
 "railing-check": '<path d="M1.5 4h13M2.5 4v13M7.5 4v13M12.5 4v6M1.5 17h9M2.5 10h10" /><circle cx="18" cy="18" r="5" /><path d="m15.7 18 1.6 1.6 3-3.2" />',
 "circuit-check": '<rect x="3" y="1.5" width="9" height="15" rx="1.5" /><path d="M7.5 4.5v5" /><circle cx="7.5" cy="12.5" r="1" /><circle cx="18" cy="18" r="5" /><path d="m15.7 18 1.6 1.6 3-3.2" />',
 "model-check": '<path d="M2 15V6l6-4 6 4v9z" /><path d="M6 15V10h4v5" /><circle cx="18" cy="18" r="5" /><path d="m15.7 18 1.6 1.6 3-3.2" />',
 "pipe-cold": '<path d="M2 8h20M2 14h20" /><path d="M12 17.5v5M9.8 18.8l4.4 2.4M14.2 18.8l-4.4 2.4" />',
 "pipe-hot": '<path d="M2 8h20M2 14h20" /><path d="M9 22c1.5-1.5-1-2.5.5-4.5M14 22c1.5-1.5-1-2.5.5-4.5" />',
 "pipe-circ": '<path d="M2 6h20M2 11h20" /><path d="M16.5 19a4 4 0 1 1-1.2-3.4" /><path d="m16 13.5-.2 2.5 2.5.2" />',
 "pipe-heat": '<path d="M2 9h20M2 15h20" /><path d="M7 2.5c1.2 1.2-1 2.3.3 4M12 2.5c1.2 1.2-1 2.3.3 4M17 2.5c1.2 1.2-1 2.3.3 4" />',
 "rain-pipe": '<path d="M5 8.5a3 3 0 0 1 .6-5.9A4.5 4.5 0 0 1 14 4a2.3 2.3 0 0 1 .2 4.5z" /><path d="m6 11-1 2.5M10 11l-1 2.5M14 11l-1 2.5" /><path d="M2 16l20 3M2 21l20 3" />',
 "fire-hose": '<circle cx="9" cy="11" r="7.5" /><circle cx="9" cy="11" r="2.5" /><path d="M9 3.5h7.5v6" /><path d="M15 9.5h3l-.8 3h-1.4z" />',
 "duct": '<path d="M1 6h22M1 18h22" /><path d="M6 4v16M18 4v16" /><path d="M9 12h6M13 9.8l2.2 2.2-2.2 2.2" />',
 "medgas-pipe": '<path d="M2 15h20M2 21h20" /><path d="M12 1.5v10M7 6.5h10" />',
 "refrigerant": '<path d="M2 7h20M2 12h20" /><path d="M12 15v8M8.5 17l7 4M15.5 17l-7 4" /><path d="M2 18h3M19 18h3" stroke-dasharray="1.5 1.5" />',
 "water-tap": '<path d="M2 9h11a4 4 0 0 1 4 4v1.5" /><path d="M2 13.5h9a1.5 1.5 0 0 1 1.5 1.5v0" /><path d="M2 7.5v7.5" /><path d="M8 9V5M5 5h6" /><path d="M17 18.5s-2 2.3-2 3.4a2 2 0 0 0 4 0c0-1.1-2-3.4-2-3.4z" />',
 "sewer": '<path d="M15 2v20M20 2v20" /><path d="M2 5l13 3.5M2 10l13 3.5" /><path d="M7 20h4" />',
 "washbasin": '<rect x="2" y="3" width="20" height="18" rx="3" /><ellipse cx="12" cy="13" rx="6.5" ry="4.5" /><path d="M12 3v5.5" /><path d="M12 13h.01" />',
 "heat-source": '<rect x="5" y="9" width="14" height="13" rx="1.5" /><path d="M8.5 13h7" /><circle cx="12" cy="17.5" r="1.5" /><path d="M8 1.5c1.3 1.3-1.1 2.5.3 4.5M12 1.5c1.3 1.3-1.1 2.5.3 4.5M16 1.5c1.3 1.3-1.1 2.5.3 4.5" />',
 "ufh": '<rect x="2.5" y="2.5" width="19" height="19" rx="1.5" /><path d="M6 6.5h12v3.5H6v3.5h12V17H6" />',
 "panel-heating": '<path d="M2.5 22V2.5H22" /><path d="M7 7.5c1.5-.9 2.5.9 4 0s2.5.9 4 0 2.5.9 4 0" /><path d="M6.5 11c-.9 1.5.9 2.5 0 4s.9 2.5 0 4" />',
 "heat-loss": '<path d="M2 11 9 5l7 6v10H2z" /><path d="M6.5 21v-5h5v5" /><path d="M18 13h5M21 11l2 2-2 2" /><path d="M18 18h5M21 16l2 2-2 2" /><path d="M9 1V3.5" />',
 "heat-scheme": '<rect x="2" y="6" width="7" height="12" rx="1" /><path d="M9 9h13M9 15h13" /><path d="M13 7l3 4V7l-3 4zM17 13l3 4v-4l-3 4z" />',
 "expansion-vessel": '<ellipse cx="12" cy="11" rx="7" ry="8" /><path d="M5 11h14" stroke-dasharray="2 1.5" /><path d="M12 19v3.5M9 22.5h6" />',
 "thermal-field": '<path d="M2 22V2h20v8H11v12z" /><path d="M2 16.5c5.5 0 9-2.5 9-6.5M5.5 22c.5-5 3.5-8 9-9M16 2c0 5-3 8-8 8" />',
 "condensation": '<path d="M3 2v20M7.5 2v20M12 2v20" /><path d="M18.5 9s-3.5 4-3.5 6.5a3.5 3.5 0 0 0 7 0C22 13 18.5 9 18.5 9z" />',
 "air-balance": '<rect x="6.5" y="3" width="11" height="18" rx="1" /><path d="M1 8.5h8M7 6.5l2 2-2 2" /><path d="M15 15.5h8M21 13.5l2 2-2 2" />',
 "hrv": '<rect x="3" y="5" width="18" height="14" rx="1" /><path d="M3 5l18 14M21 5 3 19" />',
 "extract-fan": '<circle cx="12" cy="15" r="7" /><path d="M12 15c-1-3 1-5 3-4M12 15c3 .5 3.5 3 2 4.5M12 15c-2 2-4.5 1.5-5-.5" /><path d="M12 1v4.5M9.7 3.2 12 1l2.3 2.2" />',
 "cooling": '<path d="M12 2v20M3.3 7l17.4 10M20.7 7 3.3 17" /><path d="m9 3.5 3 2 3-2M9 20.5l3-2 3 2M3.5 11.3l3.4-.3-1.4-3.2M20.5 12.7l-3.4.3 1.4 3.2M5.5 16.2l1.4-3.2-3.4-.3M18.5 7.8l-1.4 3.2 3.4.3" />',
 "valve-box": '<rect x="2" y="2.5" width="20" height="19" rx="1.5" /><path d="M5.5 9v6l6.5-3zM18.5 9v6L12 12z" /><path d="M12 12V6M10 6h4" />',
 "hospital-bed": '<path d="M2 5v15M22 13v7M2 17h20" /><path d="M2 13h20" /><path d="M5 13V9.5L11 13" /><path d="M17 3v6M14 6h6" />',
 "medical-rail": '<rect x="1.5" y="9" width="21" height="8" rx="1" /><circle cx="5.5" cy="13" r="1.6" /><circle cx="10.5" cy="13" r="1.6" /><path d="M15 11.5v3M18.5 11.5v3" /><path d="M12 1.5v5M9.5 4h5" />',
 "valve-auto": '<path d="M2 9v10l8-5zM18 9v10l-8-5z" /><path d="M10 14V6M7.5 6h5" /><path d="M20 1.5v5M17.5 4h5" />',
 "fittings": '<path d="M2 6h20M2 11h7.5v11M14.5 22V11H22" /><path d="M6 4v9M18 4v9M8 18h3M13 18h3" />',
 "place-building": '<rect x="2" y="2" width="20" height="20" rx="1" stroke-dasharray="2.5 2" /><path d="M7 17v-5.5L12 7.5l5 4V17z" />',
 "place-point": '<circle cx="6" cy="18" r="2.5" /><path d="M6 15.5V11l5.5-4.5L17 11v7H8.5" /><path d="M19 2v6M16 5h6" />',
 "place-exact": '<path d="M2 2v20" /><path d="M9 21v-7.5l4.5-3.5 4.5 3.5V21z" /><path d="M2 7h11.5M4.5 5 2 7l2.5 2M11 5l2.5 2-2.5 2" />',
 "coords-reset": '<path d="M3 21V4M3 21h17" /><path d="m1 6 2-2.5L5 6M18 19l2.5 2-2.5 2" /><path d="M17.5 10A5 5 0 1 1 13 5" /><path d="M12 3 14 5l-2 2" />',
 "coord-mark": '<path d="M1.5 19h7M5 15.5v7" /><path d="M5 19 11 12h11" /><path d="M12 7.5h10" />',
 "utility-line": '<path d="M1 12h4.5M10.5 12h3M18.5 12H23" /><circle cx="8" cy="12" r="2.5" /><circle cx="16" cy="12" r="2.5" /><path d="M1 5h22" stroke-dasharray="3 2" />',
 "site-catalogue": '<rect x="2.5" y="2.5" width="19" height="19" rx="1.5" /><circle cx="12" cy="12" r="6" /><path d="M8 10h8M7 12h10M8 14h8" />',
 # the plumbing's site plan (2026-12-30): the house on its plot, its
 # pipe through a chamber to the main
 "zti-site": '<path d="M2 16V2h20v14z" stroke-dasharray="3 2" /><path d="M8 5h8v7H8z" /><path d="M1 20.5h22" /><path d="M12 12v8.5" /><circle cx="12" cy="16" r="1.6" />',
 "soak-well": '<path d="M2 6h20" /><path d="M7 3h10v8H7z" /><path d="M10 11v11h4V11" /><path d="M2 9h5" /><path d="M10 15h2M10 18h2" />',
 "rain-soak": '<path d="M6 8a3 3 0 0 1 .6-5.9A4.5 4.5 0 0 1 15 3.5a2.3 2.3 0 0 1 .2 4.5z" /><path d="M8 10.5v2M12 10.5v2M16 10.5v2" /><path d="M1 15h22" /><rect x="6" y="17" width="12" height="5" /><path d="M10 17v5M14 17v5" />',
 # a cesspit under the ground: its cover on the ground, the inlet in
 # the kind of ground surface outlined in the site plan (2026-12-15): a
 # road between its edges, outlined
 "ground-surface": '<path d="M5 22 9 2M15 2l4 20" /><path d="M12 3v3M12 9.5v3M12 16v3.5" /><path d="M1 20.5V4.5h2M23 20.5V4.5h-2" stroke-dasharray="2 1.5" />',
 # a turning area at a dead-end road's end (George 2026-12-17): the road
 # coming in, widening to the figure of the draft STN 73 6110, a turning
 # arrow inside
 "road-axis": '<path d="M3 22c0-8 4-13 13-14h6" /><path d="M9 22c0-5 2-8 7-8h6" /><path d="M6 22c0-6.5 3-10.5 10-11h6" stroke-dasharray="2 2" />',
 "footpath": '<path d="M4 22 10 2M14 22 20 2" /><circle cx="10" cy="17" r="1.2" /><circle cx="13" cy="12" r="1.2" /><circle cx="11.5" cy="7" r="1.2" />',
 "turning-area": '<path d="M1 9.5h6.5L15 3.5l6 4v9l-6 4-7.5-6H1" /><path d="M17 14.5a3.5 3.5 0 1 0-3.5 1" /><path d="m12 14 1.5 1.5L12 17" />',
 "cesspit": '<path d="M1 6h7.5M16.5 6H23" /><rect x="5" y="9" width="17" height="12" rx="1" /><path d="M10.5 9V6h4v3" /><path d="M9.5 5h6" /><path d="M0.5 13h4.5M3 11l2 2-2 2" /><path d="M8 16.5h11" stroke-dasharray="2 1.5" />',
 "retention-tank": '<rect x="3" y="5" width="15" height="15" rx="1" /><path d="M3 11c2.5 1.5 5-1.5 7.5 0s5-1.5 7.5 0" /><path d="M18 17h4.5M20.5 15l2 2-2 2" /><path d="M10.5 1v4" />',
 "bill": '<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" /><path d="M14 2v6h6" /><path d="M15.5 12.4a3.6 3.6 0 1 0 0 5.2" /><path d="M8.5 14h5M8.5 16h5" />',
 "legend": '<rect x="2.5" y="2.5" width="19" height="19" rx="1.5" /><rect x="5.5" y="6" width="4" height="3" /><path d="M12 7.5h6.5" /><path d="M5.5 12h4" stroke-dasharray="1.5 1" /><path d="M12 12h6.5" /><path d="M5.5 15h4v3h-4zM5.5 18l4-3" /><path d="M12 16.5h6.5" />',
 "window-editor": '<rect x="2" y="2" width="14" height="19" /><path d="M9 2v19M2 10.5h14" /><path d="m21.6 11.4-6.1 6.1-2.8.7.7-2.8 6.1-6.1a1.5 1.5 0 0 1 2.1 2.1z" />',
 "new-sheet": '<rect x="2" y="5" width="17" height="15" rx="1" /><path d="M10 15h9M10 15v5M14.5 15v5" /><path d="M20 1v6M17 4h6" />',
 "pen-weights": '<path d="M3 5h18" stroke-width="0.9" /><path d="M3 11h18" stroke-width="2" /><path d="M3 18h18" stroke-width="3.4" />',
 "levels-manager": '<path d="M2 5.5h13M2 12h13M2 18.5h13" stroke-dasharray="3 1.8" /><path d="m19 3 2.5 2.5L19 8 16.5 5.5zM19 9.5l2.5 2.5-2.5 2.5-2.5-2.5zM19 16l2.5 2.5L19 21l-2.5-2.5z" />',
 "norm-tables": '<path d="M4 20V5a3 3 0 0 1 3-3h13v16H7a3 3 0 0 0-3 3 3 3 0 0 0 3 3h13" /><path d="M8 6.5h8.5M8 10h8.5M8 13.5h8.5M12 6.5v7" />',
 "element-library": '<path d="M3 21h18" /><rect x="4" y="3" width="4" height="18" rx="0.5" /><rect x="9.5" y="6" width="4" height="15" rx="0.5" /><path d="M15.5 21v-5a4 4 0 0 1 4-4h1.5" /><path d="M18.5 21v-4.5a1.5 1.5 0 0 1 1.5-1.5h1" />',
 "stacked-copies": '<rect x="2.5" y="2.5" width="13" height="13" rx="1" /><rect x="8.5" y="8.5" width="13" height="13" rx="1" stroke-dasharray="2 1.6" /><path d="m12.5 12.5 5 5M17.5 12.5l-5 5" />',
 # detached from what it was made from: two ends of a broken link
 "unlink": '<path d="M15 7h2a5 5 0 0 1 0 10h-2M9 17H7A5 5 0 0 1 7 7h2" />',
 "ifc": '<path d="M12 2 3 7v10l9 5 9-5V7z" /><path d="M3 7l9 5 9-5M12 12v10" /><path d="M16.5 4.5 7.5 9.5" />',
 # the statics' loads and take-down (George 2026-12-03)
 # the timber roof check: a frame (rafters, collar, post) and a tick
 "roof-check": '<path d="M2 15 12 6l10 9" /><path d="M5.5 12h13M12 6v6" /><circle cx="18" cy="18" r="5" /><path d="m15.7 18 1.6 1.6 3-3.2" />',
 # an RC lintel between two supports, a column and a wall (George 2026-12-09)
 "lintel-free": '<rect width="20" height="4" x="2" y="4" rx="1" /><rect width="4" height="14" x="2" y="8" /><rect width="4" height="14" x="18" y="8" /><path d="M18 12l4-3M18 17l4-3M18 22l4-3" /><path d="M8 15h8" /><path d="m10 13-2 2 2 2" /><path d="m14 13 2 2-2 2" />',
 "rebar-detail": '<rect width="14" height="12" x="2" y="3" rx="1" /><circle cx="5.5" cy="6.5" r="1.2" /><circle cx="12.5" cy="6.5" r="1.2" /><circle cx="5.5" cy="11.5" r="1.2" /><circle cx="12.5" cy="11.5" r="1.2" /><path d="M15 14h4l3 3v5h-7z" /><path d="M17 19h3" />',
 "statics-loads": '<path d="M3 13h18" /><path d="M5 13l-2 5h4z" /><path d="M19 13l-2 5h4z" /><path d="M8 3v7" /><path d="m6 8 2 2 2-2" /><path d="M16 3v7" /><path d="m14 8 2 2 2-2" />',
 # the steel frame computed in space: posts, beams, crossed rods (George 2026-12-07)
 "steel-frame-3d": '<path d="M3 22V9h13v13" /><path d="M3 9l5-5h13v13l-5 5" /><path d="M3 9l13 13M16 9 3 22" stroke-dasharray="2 1.5" /><path d="M1 22h4M14 22h4" />',
 # a prefabricated roof truss (George 2026-12-06)
 "roof-truss": '<path d="M1.5 18h21" /><path d="M1.5 18 12 5.5 22.5 18" /><path d="M6.5 18l2.5-6 3 6 3-6 2.5 6" />',
 "snap-endpoint": '<rect x="6" y="6" width="12" height="12" />',
 "snap-midpoint": '<path d="M12 5.5 19.5 18.5h-15z" />',
 "snap-intersection": '<path d="m6 6 12 12M18 6 6 18" />',
 "snap-perpendicular": '<path d="M4 19h16M10 19V5M10 14h5v5" />',
 "snap-nearest": '<path d="M6 5h12L6 19h12z" />',
 "snap-centre": '<circle cx="12" cy="12" r="7" /><circle cx="12" cy="12" r="1" />',
 "snap-quadrant": '<path d="M12 4.5 19.5 12 12 19.5 4.5 12z" />',
 "snap-axis": '<path d="M3 12h18M12 3v18" stroke-dasharray="2.5 2.5" />',
 # top/bottom edge level (Kóta hornej/spodnej hrany, George 2026-12-12):
 # a dot on the element, a leader to a box of two rows (H.H., S.H.)
 "edge-level": '<circle cx="3.5" cy="20.5" r="1.6" fill="currentColor" stroke="none" /> <path d="M4.6 19.4 9 12" /> <rect x="9" y="3" width="13.5" height="18" /> <path d="M9 12h13.5" /> <path d="M11.5 7.5h3M17 7.5h3M11.5 16.5h3M17 16.5h3" stroke-width="1.5" />',
 # the Level tool and the project browser's group buttons
 "spot-level": '<path d="M8 16l-3.5-5h7z" fill="currentColor" stroke="none" /> <path d="M2 16h20" /> <path d="M8 11L13 6h9" /> <path d="M15 3.5h2" />',
 "level": '<path d="M2 14h12" stroke-dasharray="3 2" /> <circle cx="18" cy="14" r="3.5" /> <path d="M18 10.5V14h3.5M18 14v3.5h-3.5" /> <path d="M3 7h9" />',
 "plus": '<path d="M5 12h14M12 5v14" />',
 # the project browser's sort button, and alignment tracking in the snap list
 "sort-by-level": '<path d="M3 6h8M3 12h6M3 18h4" /> <path d="M17 4v16M13 16l4 4 4-4" />',
 "snap-track": '<path d="M3 8h18M16 3v18" stroke-dasharray="2.5 2.5" /> <circle cx="16" cy="8" r="2" />',
 # the Align tool, temporary guides, annotation styles and sheet templates
 "align-tool": '<path d="M4 3v18" stroke-dasharray="2.5 2" /> <rect x="8" y="5" width="12" height="5" /> <rect x="8" y="14" width="7" height="5" />',
 "snap-guides": '<path d="M2 16h20M7 21 19 3" stroke-dasharray="2.5 2" /> <circle cx="13.7" cy="12" r="2.5" />',
 "anno-styles": '<path d="M3 17h12" /> <path d="m3 14 3 6M12 14l3 6" /> <circle cx="18" cy="17" r="2" /> <path d="M5 4h14M12 4v7" />',
 "sheet-template": '<rect x="3" y="4" width="18" height="16" /> <path d="M11 14h10M11 14v6M16 14v6" />',
 # the Stair tool: a flight seen from the side, with its handrail
 "stair": '<path d="M3 21h4v-4h4v-4h4V9h4V5h2v16z" /> <path d="M3 14 12 5" />',
 # X-ray and hidden elements: a see-through (dashed) wall with the solid
 # beam inside it showing, unlike the Wall opening tool's solid frame
 "xray": '<rect x="7" y="2.5" width="10" height="19" rx="1" stroke-dasharray="2.5 2" /> <path d="M2 10h20v4H2z" fill="currentColor" fill-opacity=".35" />',
 # how the 3D view draws: shaded with edges, hidden line, wireframe
 "render-edges": '<path d="M3 9h12v12H3z" fill="currentColor" fill-opacity=".3" /> <path d="m3 9 6-6h12v12l-6 6M15 9l6-6" fill="currentColor" fill-opacity=".15" />',
 "render-hidden-line": '<rect x="3" y="9" width="12" height="12" /> <path d="m3 9 6-6h12v12l-6 6M15 9l6-6" />',
 "render-wireframe": '<rect x="3" y="9" width="12" height="12" /> <path d="m3 9 6-6h12v12l-6 6M15 9l6-6" /> <path d="M9 3v12h12M9 15l-6 6" stroke-dasharray="2 1.5" />',
 # editing an element's outline: a shape with corner grips and an added one
 "edit-outline": '<path d="M5 19 4 6l12-2 4 13z" /> <rect x="2.5" y="4.5" width="3" height="3" /> <rect x="14.5" y="2.5" width="3" height="3" /> <rect x="18.5" y="15.5" width="3" height="3" /> <path d="m12 16.5 2 2-2 2-2-2z" />',
 # crop boxes (section boxes) of 3D views: a dashed box with grips
 "crop-box": '<path d="M4 7.5 12 3l8 4.5v9L12 21l-8-4.5z" stroke-dasharray="2.5 2" /> <path d="M4 7.5 12 12l8-4.5M12 12v9" /> <rect x="10.5" y="1.5" width="3" height="3" /> <rect x="10.5" y="19.5" width="3" height="3" />',
 # element types, curtain walls, wall openings and shafts
 "curtain-wall": '<rect x="3" y="3" width="18" height="18" /> <path d="M9 3v18M15 3v18M3 12h18" />',
 "wall-opening": '<rect x="3" y="3" width="18" height="18" rx="2" /> <rect x="8" y="8" width="8" height="8" stroke-dasharray="2 2" />',
 "shaft": '<path d="M3 8h18M3 16h18" /> <rect x="9" y="3" width="6" height="18" stroke-dasharray="2 2" />',
 "element-types": '<rect x="3" y="3" width="7" height="7" /> <rect x="14" y="3" width="7" height="7" /> <rect x="3" y="14" width="7" height="7" /> <path d="M14 17.5h7M17.5 14v7" />',
 # furniture and fixtures: the Object tool and the Catalogue
 "sofa": '<path d="M5 11V8a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v3" /> <path d="M3 13a2 2 0 0 1 4 0v2h10v-2a2 2 0 0 1 4 0v4H3z" /> <path d="M5 17v2M19 17v2" />',
 # building services fixtures: a lighting point, for the fixture schedule
 "fixtures": '<circle cx="12" cy="10" r="6.5" /> <path d="m7.4 5.4 9.2 9.2M16.6 5.4l-9.2 9.2M9 20h6" />',
 # footings, and copying or moving elements to other levels
 "footing": '<path d="M9 3v11M15 3v11" /> <rect x="3" y="14" width="18" height="6" /> <path d="M1 10h4M19 10h4" stroke-dasharray="2 1.5" />',
 "copy-levels": '<path d="M2 7h11M2 19h11" stroke-dasharray="3 2" /> <rect x="15" y="2" width="6" height="5" /> <rect x="15" y="14" width="6" height="5" stroke-dasharray="2 1.5" /> <path d="M18 8.5v4M16.5 11l1.5 1.5 1.5-1.5" />',
 "move-level": '<path d="M2 7h11M2 19h11" stroke-dasharray="3 2" /> <rect x="15" y="14" width="6" height="5" /> <path d="M18 2v10M15.5 9.5 18 12l2.5-2.5" />',
 # extrusions, sweeps and voids: an outline pulled up, a profile along a
 # path, a dashed solid cutting a block
 "extrusion": '<path d="M4 17 9 20l11-4-5-3z" /> <path d="M4 17V7l5 3v10M9 10l11-4v10M4 7l11-4 5 3" />',
 "sweep": '<path d="M3 15h18v4H3z" /> <path d="M3 15c3-8 15-8 18 0" stroke-dasharray="2.5 2" /> <path d="M6 11V7h4v4" />',
 "void": '<rect x="3" y="3" width="18" height="18" /> <rect x="7" y="9" width="10" height="12" stroke-dasharray="2 2" /> <path d="M7 9a5 5 0 0 1 10 0" stroke-dasharray="2 2" />',
 # screen walls: a wall of pierced blocks
 "screen-wall": '<rect x="2" y="4" width="20" height="16" /> <rect x="5" y="7" width="4" height="4" /> <rect x="10" y="7" width="4" height="4" /> <rect x="15" y="7" width="4" height="4" /> <rect x="5" y="13" width="4" height="4" /> <rect x="10" y="13" width="4" height="4" /> <rect x="15" y="13" width="4" height="4" />',
 # the site: ground with a contour, paving units, a tree, a car
 "terrain": '<path d="M2 18c4-6 8-2 11-6s6-4 9-2v10H2z" /> <path d="M2 14c3-3 6-1 9-4" stroke-dasharray="2 2" />',
 "paving": '<rect x="3" y="3" width="18" height="18" /> <path d="M3 9h18M3 15h18M9 3v6M15 3v6M6 9v6M12 9v6M18 9v6M9 15v6M15 15v6" />',
 "tree": '<circle cx="12" cy="10" r="7" /> <path d="M12 17v5M9 22h6" /> <path d="M9 10h6M12 7v6" />',
 "car": '<path d="M3 16v-4l2-4h10l3 4h3v4z" /> <circle cx="7" cy="17" r="2" /> <circle cx="17" cy="17" r="2" /> <path d="M6 12h11" />',
 # rooms, room separators and ceilings
 "room": '<path d="M3 3h18v18H3z" /> <path d="M3 13h6M14 3v6" stroke-dasharray="2 1.5" /> <path d="M10 15.5h7M10 18.5h4" />',
 "room-separator": '<path d="M3 3h18v18H3z" /> <path d="M12 3v18" stroke-dasharray="3 2" /> <circle cx="12" cy="3" r="1.5" /> <circle cx="12" cy="21" r="1.5" />',
 "ceiling": '<path d="M2 4h20" /> <path d="M3 8h18" /> <path d="M7 8v3M17 8v3" /> <path d="M9.5 15a2.5 2.5 0 0 0 5 0z" /> <path d="M12 8v7M4 20h16" stroke-dasharray="2 1.5" />',
 # detailing: callouts, detail components and junction rules
 "callout": '<rect x="3" y="3" width="11" height="11" stroke-dasharray="2.5 2" /> <path d="m14 14 3 3" /> <circle cx="19" cy="19" r="3" />',
 "detail-component": '<path d="M3 20h18" /> <path d="M3 8c2-3 3 3 5 0s3 3 5 0 3 3 5 0 2 2 3 0" /> <path d="M3 14h18" stroke-width="3" />',
 "join": '<rect x="3" y="3" width="8" height="18" /> <path d="M11 9h10v6H11" /> <path d="M7 3v18M11 12h10" stroke-dasharray="2 1.5" />',
}
# Brief 02's final icon set (boards/IconSetFinal.png): Lucide's grammar, a
# 24 grid, 2.0 stroke, round caps and joins. Lucide icons kept as they are:
names+="""align-start-vertical lamp-ceiling tree-deciduous circle-dot-dashed square-arrow-out-up-right layout-panel-left arrow-up-to-line align-left settings log-out""".split()
# the discipline tabs (building services, cadastre)
names+="""droplet droplets flame wind zap heater fan plug lightbulb waves thermometer landmark cylinder heart-pulse rows-3 columns-3 layout-grid gauge book-check""".split()
FINAL={
 # model
 "wall": '<rect x="3" y="3" width="18" height="18" rx="2" /> <path d="M3 9h18M3 15h18M9 3v6M15 3v6M12 9v6M7 15v6M17 15v6" />',
 "door": '<path d="M3 21h18" /> <path d="M6 21V4h11v17" /> <path d="M6 4l6 2v15" /> <path d="M10 12.5v1" />',
 "shaft": '<path d="M9 3v18M15 3v18" stroke-dasharray="2.5 2" /> <path d="M3 8h6M15 8h6M3 16h6M15 16h6M9 12h6" />',
 "column": '<rect x="7" y="2" width="10" height="20" rx="2" />',
 "beam": '<rect x="2" y="7" width="20" height="10" rx="2" />',
 "slab": '<path d="M2 10 12 5l10 5-10 5z" /> <path d="M2 10v3l10 5 10-5v-3" />',
 "stair": '<path d="M4 20h3v-3h3v-3h3v-3h3V8h3V5" />',
 "footing": '<path d="M9 3h6v9H9z" /> <path d="M4 12h16v6H4z" /> <path d="M3 21h18" />',
 "object": '<path d="M5 11V8a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v3" /> <path d="M3 13a2 2 0 0 1 4 0v2h10v-2a2 2 0 0 1 4 0v4H3z" /> <path d="M5 17v2M19 17v2" />',
 "extrusion": '<path d="M3 17l9-4.5 9 4.5-9 4.5z" /> <path d="M12 15V3M8.5 6.5 12 3l3.5 3.5" />',
 "sweep": '<path d="M3 21c5 0 6-10 12-12" /> <rect x="15" y="4" width="5" height="6" rx="1" />',
 "void": '<path d="M12 3 20 7.5v9L12 21l-8-4.5v-9z" /> <path d="M4 7.5 12 12l8-4.5M12 12v9" /> <path d="M8.5 11v4l3.5 2" stroke-dasharray="1.5 1.5" />',
 "room": '<rect x="3" y="3" width="18" height="18" rx="1" /> <path d="M3 12h5M14 3v5" /> <path d="M10 16h6M12 19h2" />',
 "ceiling": '<path d="M3 5h18" /> <path d="M6 5v2M10 5v2M14 5v2M18 5v2" /> <path d="M3 19h18" />',
 "window": '<rect x="4" y="3" width="16" height="16" rx="1" /> <path d="M12 3v16M4 11h16" /> <path d="M2 21h20" />',
 "opening": '<path d="M4 21V3h16v18h-5v-7a3 3 0 0 0-6 0v7z" />',
 # a niche: the wall in plan, thinner where it is recessed
 "niche": '<path d="M2 7h6v5h8V7h6" /> <path d="M2 17h20" />',
 "railing": '<path d="M3 5h18M3 19h18" /> <path d="M5 5v14M9 5v14M12 5v14M15 5v14M19 5v14" />',
 "room-separator": '<rect x="3" y="3" width="18" height="18" rx="1" /> <path d="M12 3v18" stroke-dasharray="2.5 2.5" /> <path d="M6 7h3M15 17h3" />',
 "curtain-wall": '<rect x="3" y="3" width="18" height="18" rx="1" /> <path d="M12 3v18M3 12h18" /> <path d="m6 9 3-3M15 18l3-3" />',
 "screen-wall": '<rect x="3" y="3" width="18" height="18" rx="1" /> <path d="m7.5 5 2.5 2.5-2.5 2.5L5 7.5zM16.5 5 19 7.5 16.5 10 14 7.5zM7.5 14l2.5 2.5L7.5 19 5 16.5zM16.5 14l2.5 2.5-2.5 2.5-2.5-2.5z" />',
 "fixtures": '<path d="M12 3v4" /> <path d="M10 3h4" /> <path d="M4 10h16a8 8 0 0 1-16 0z" />',
 # site
 "terrain": '<path d="M2 16c2.5-2 5-2 7.5 0s5 2 7.5 0" /> <path d="M2 20c2.5-2 5-2 7.5 0s5 2 7.5 0s3-1.5 5-1" /> <circle cx="17" cy="6" r="2.5" /> <path d="M17 8.5V13" />',
 "paving": '<path d="M9 3h6M8.5 3 6 21M15.5 3 18 21" /> <path d="M8 7h8M7.5 11h9M7 15h10" /> <path d="M12 7v4M10 11v4M14 11v4M12 15v6" />',
 "planting": '<path d="M12 21v-7" /> <path d="M8 21h8" /> <path d="M8 14a4 4 0 0 1-1.5-7.7A5 5 0 0 1 16 5a4 4 0 0 1 0 9z" />',
 # views
 "section": '<circle cx="5" cy="6" r="2.5" /> <circle cx="5" cy="18" r="2.5" /> <path d="M7 7.5 14 12M7 16.5l4.5-3" /> <path d="M15 12h2M19.5 12h2" />',
 "callout": '<rect x="3" y="3" width="11" height="11" rx="1" /> <path d="m14 14 6 6" /> <path d="M20 15v5h-5" />',
 "elevation": '<path d="M3 21V10l6-6 6 6v11z" /> <path d="M7 21v-5h4v5" /> <path d="M18 12h4M20 10l2 2-2 2" />',
 "crop-box": '<path d="M12 4.5 18.5 8v8L12 19.5 5.5 16V8z" stroke-dasharray="2 2" /> <path d="M3 7V3h4M17 3h4v4M21 17v4h-4M7 21H3v-4" />',
 "frame-all": '<path d="M3 7V3h4M17 3h4v4M21 17v4h-4M7 21H3v-4" /> <rect x="8" y="8" width="8" height="8" rx="1" />',
 "hidden-elements": '<rect x="4" y="4" width="16" height="16" stroke-dasharray="2 2" /> <path d="m3 3 18 18" />',
 "hidden-colour": '<rect x="3" y="3" width="18" height="18" rx="1" stroke-dasharray="2.5 2" /> <rect x="8" y="8" width="8" height="8" fill="currentColor" fill-opacity=".4" />',
 "xray": '<rect x="8" y="3" width="8" height="18" rx="1" stroke-dasharray="2.5 2" /> <path d="M3 10h18v4H3z" />',
 # annotate
 "dimension": '<path d="M3 7v10M21 7v10M6 12h12" /> <path d="M8 9.5 5.5 12 8 14.5M16 9.5l2.5 2.5-2.5 2.5" />',
 "angle": '<circle cx="12" cy="5" r="2" /> <path d="M11 7 5 20M13 7l6 13" /> <path d="M7.5 15a6 6 0 0 0 9 0" />',
 "arc-length": '<path d="M5 19C5 11 11 5 19 5" /> <circle cx="5" cy="19" r="2" /> <circle cx="19" cy="5" r="2" />',
 "detail-component": '<path d="M2 12h2l2-4 3 8 3-8 3 8 3-8 2 4h2" />',
 "draft-line": '<path d="M4 20 20 4" /> <circle cx="4" cy="20" r="1.5" /> <circle cx="20" cy="4" r="1.5" />',
 "polyline": '<path d="M3 19 8 8l6 7 7-11" /> <circle cx="3" cy="19" r="1.3" /> <circle cx="21" cy="4" r="1.3" />',
 "slope-dim": '<path d="M2 20 22 10" /> <path d="M17 4.5 6 10" /> <path d="m6 10 3.6-.1M6 10l2-3" /> <path d="M15 20h7" stroke-dasharray="2 1.5" />',
 "arc-3pt": '<path d="M4 18A9 9 0 0 1 20 18" /> <circle cx="4" cy="18" r="1.5" /> <circle cx="20" cy="18" r="1.5" /> <circle cx="12" cy="9.1" r="1.5" />',
 # a circle or arc about its centre (Kružnica, 2026-12-11): three
 # quarters round, its centre and radius
 "circle-centre": '<path d="M20 12A8 8 0 1 1 12 4" /> <circle cx="12" cy="12" r="1.5" /> <path d="M12 12 17.7 6.3" stroke-dasharray="2 1.6" /> <circle cx="12" cy="4" r="1.5" /> <circle cx="20" cy="12" r="1.5" />',
 # a drafted point (Bod, 2026-12-11): a small cross
 # a 2D fill (Výplň, 2026-12-18): an outline hatched
 "fill-hatch": '<path d="M3 5h18v15H3z" /> <path d="M3 11l6-6M3 17 15 5M7 20 21 6M13 20l8-8" />',
 "point-cross": '<path d="M6 4l12 12M18 4 6 16" /> <path d="M3 21h18M3 19v4M21 19v4" />',
 "curve-line": '<path d="M3 18c3-9 6-9 9-4s6 5 9-6" /> <circle cx="3" cy="18" r="1.3" /> <circle cx="21" cy="8" r="1.3" />',
 # drafting and datums
 "guide": '<path d="m3 21 18-18" stroke-dasharray="2.5 2.5" /> <circle cx="12" cy="12" r="2.5" />',
 "guide-lines": '<path d="M3 10h9M12 2v9" stroke-dasharray="2 2" /> <path d="m13 13 8 3-3.5 1.5L16 21z" />',
 "level": '<path d="M3 9h13M3 15h13" /> <path d="M17 6.5 21 9l-4 2.5zM17 12.5l4 2.5-4 2.5z" />',
 "copy-levels": '<path d="M3 7h9M3 17h9" /> <path d="M7.5 9.5v5M5.5 12.5l2 2 2-2" /> <rect x="15" y="3" width="6" height="6" rx="1" /> <rect x="15" y="14" width="6" height="6" rx="1" stroke-dasharray="2 1.5" />',
 "switch-join": '<path d="M5 3v18M5 7h12M5 13h8" /> <path d="M9 7v6" /> <path d="M15 17a3 3 0 0 0 5-2l1 1" /> <path d="M20 15v2h-2" />',
 # view controls
 "units": '<path d="M21.3 15.3a2.4 2.4 0 0 1 0 3.4l-2.6 2.6a2.4 2.4 0 0 1-3.4 0L2.7 8.7a2.41 2.41 0 0 1 0-3.4l2.6-2.6a2.41 2.41 0 0 1 3.4 0Z" /> <path d="m14.5 12.5 2-2M11.5 9.5l2-2M8.5 6.5l2-2M17.5 15.5l2-2" />',
 "colour-scheme": '<rect x="3" y="4" width="5" height="5" rx="1" /> <rect x="3" y="15" width="5" height="5" rx="1" /> <path d="M11 6.5h10M11 17.5h10M5.5 9v6" />',
 "underlay": '<path d="M12 4 21 9l-9 5-9-5z" /> <path d="m3 14 9 5 9-5" stroke-dasharray="2.5 2" />',
 "frame-selection": '<path d="M3 7V3h4M17 3h4v4M21 17v4h-4M7 21H3v-4" /> <circle cx="12" cy="12" r="1.5" />',
 "maximise": '<path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7" />',
 # element actions
 "edit-outline": '<path d="M4 20 3 8l8-5 5 5" /> <path d="m13 19 7-7-3-3-7 7v3z" />',
 "duplicate": '<rect x="8" y="8" width="13" height="13" rx="2" /> <path d="M4 16V5a1 1 0 0 1 1-1h11" /> <path d="M14.5 11.5v6M11.5 14.5h6" />',
 "select-similar": '<rect x="3" y="3" width="7" height="7" rx="1" /> <rect x="14" y="3" width="7" height="7" rx="1" /> <rect x="3" y="14" width="7" height="7" rx="1" /> <path d="m14 14 7 3-3 1-1 3z" />',
 "frame": '<path d="M3 7V3h4M17 3h4v4M21 17v4h-4M7 21H3v-4" /> <circle cx="12" cy="12" r="1.5" />',
 "flip": '<path d="M12 3v18" /> <path d="M8 7 3 12l5 5zM16 7l5 5-5 5z" />',
 "make-type": '<rect x="3" y="3" width="8" height="8" rx="1" /> <rect x="13" y="3" width="8" height="8" rx="1" /> <rect x="3" y="13" width="8" height="8" rx="1" /> <rect x="13" y="13" width="8" height="8" rx="1" />',
 "attach-top": '<path d="M4 3h16" /> <path d="M7 21V7h10v14" /> <path d="M12 16V8M9.5 10.5 12 8l2.5 2.5" />',
 "select-tagged": '<path d="M12.6 2.6A2 2 0 0 0 11.2 2H4a2 2 0 0 0-2 2v7.2a2 2 0 0 0 .6 1.4l7 7" /> <circle cx="7.5" cy="7.5" r="1" /> <path d="m13 13 8 3-3.5 1.5L16 21z" />',
 "straighten-leader": '<path d="M4 20 20 4" /> <path d="M4 14c3-1 4-3 5-6" stroke-dasharray="2 2" /> <path d="M15 4h5v5" />',
 # files
 "freecad": '<path d="M5 21V3h10M5 11h7" /> <circle cx="17.5" cy="16.5" r="2" /> <path d="M17.5 12v1.5M17.5 19.5V21M13 16.5h1.5M20.5 16.5H22M14.3 13.3l1 1M19.7 18.7l1 1M14.3 19.7l1-1M19.7 14.3l1-1" />',
 # roof shapes in the Shape list
 "roof-flat": '<path d="M3 8h18v3H3z" /> <path d="M5 11v9M19 11v9" />',
 "roof-mono": '<path d="M4 20v-9l16-6v15" /> <path d="M3 20h18" />',
 "roof-gable": '<path d="M3 11 12 4l9 7" /> <path d="M5 9.5V20h14V9.5" />',
 "roof-hip": '<path d="M3 13 7 7h10l4 6z" /> <path d="M5 13v7h14v-7" />',
 "roof-half-hip": '<path d="M3 13 9 6h6l6 7" /> <path d="M7 8.3 5 13v7h14v-7l-2-4.7" />',
 "roof-pyramid": '<path d="M3 13 12 4l9 9z" /> <path d="M12 4l2.5 9M5 13v7h14v-7" />',
 "roof-mansard": '<path d="M3 13 6.5 7 12 4l5.5 3 3.5 6z" /> <path d="M5 13v7h14v-7" />',
 "roof-arch": '<path d="M4 12a8 7 0 0 1 16 0v8H4z" /> <path d="M4 12h16" />',
 # the modifiers (MU38)
 "mod-array": '<rect x="2" y="8" width="5" height="8" /><rect x="9.5" y="8" width="5" height="8" /><rect x="17" y="8" width="5" height="8" />',
 "mod-radial": '<circle cx="12" cy="12" r="2" /><rect x="10.5" y="2" width="3" height="4" /><rect x="10.5" y="18" width="3" height="4" /><rect x="2" y="10.5" width="4" height="3" /><rect x="18" y="10.5" width="4" height="3" />',
 "mod-path": '<path d="M3 20C7 10 17 15 21 4" /><circle cx="5.5" cy="15" r="1.5" /><circle cx="12" cy="12.5" r="1.5" /><circle cx="18" cy="9" r="1.5" />',
 "mod-panels": '<rect x="3" y="3" width="8" height="8" /><rect x="13" y="3" width="8" height="8" /><rect x="3" y="13" width="8" height="8" /><rect x="13" y="13" width="8" height="8" />',
 "mod-louvres": '<path d="M4 3v18" /><path d="M4 5l10 3M4 11l10 3M4 17l10 3" />',
 "mod-bevel": '<path d="M4 21V11l7-7h9" />',
 "mod-shell": '<path d="M3 4h18v16H3z" /><path d="M7 4v12h10V4" />',
 # Mirror copy: the original kept, its mirrored twin filled
 "mirror-copy": '<path d="m3 7 5 5-5 5V7" /> <path d="m21 7-5 5 5 5V7" fill="currentColor" /> <path d="M12 2v20" stroke-dasharray="2 2" />',
 "offset": '<rect x="8" y="8" width="8" height="8" /><path d="M3 8V3h5M16 3h5v5M21 16v5h-5M8 21H3v-5" />',
 "sel-box": '<rect x="4" y="5" width="16" height="14" stroke-dasharray="3 2" />',
 "sel-circle": '<circle cx="12" cy="12" r="8" stroke-dasharray="3 2" />',
 "sel-lasso": '<path d="M7 18c-3-2-4-6-1-9s9-4 12-1 2 8-3 9c-3 1-6 0-6-2" stroke-dasharray="3 2" /><path d="M8 18l-2 4" />',
 "sel-new": '<rect x="5" y="5" width="14" height="14" />',
 "sel-add": '<rect x="3" y="3" width="11" height="11" /><rect x="10" y="10" width="11" height="11" /><path d="M15.5 13v6M12.5 16h6" />',
 "sel-sub": '<rect x="3" y="3" width="11" height="11" /><rect x="10" y="10" width="11" height="11" /><path d="M12.5 16h6" />',
 "sel-invert": '<rect x="3" y="3" width="11" height="11" /><rect x="10" y="10" width="11" height="11" /><path d="M10 10h4v4h-4z" />',
 "sel-intersect": '<rect x="3" y="3" width="11" height="11" stroke-dasharray="2 2" /><rect x="10" y="10" width="11" height="11" stroke-dasharray="2 2" /><path d="M10 10h4v4h-4z" />',
 # Trim/Extend: a wall run to a line (Revit's TR)
 "trim-extend": '<path d="M3 17h10" /><path d="M13 3v18" stroke-dasharray="2 2" /><path d="M17 7v10" /><path d="M3 7h6" /><path d="m7 5 2 2-2 2" /><path d="m19 15-2 2-2-2" />',
 "split": '<rect x="3" y="5" width="18" height="14" rx="1" /><path d="M14 2 10 22" />',
 "field": '<path d="M9 3H7v6l-2 3 2 3v6h2M15 3h2v6l2 3-2 3v6h-2" />',
 "text-tool": '<path d="M4 7V4h16v3M9 20h6M12 4v16" />',
 "image": '<rect x="3" y="3" width="18" height="18" rx="2" /><circle cx="9" cy="9" r="2" /><path d="M21 15 16 10 5 21" />',
 "log": '<path d="m8 4-4 4 4 4M16 4l4 4-4 4" /><path d="M4 16h16M4 20h11" />',
 "problem": '<path d="M12 3 2 20h20z" /><path d="M12 10v4M12 17h.01" />',
 "corner-mitre": '<path d="M4 20V9l5-5h11v6h-7l-3 3v7z" /><path d="M10 13 4 9" />',
 "corner-butt": '<path d="M4 20V4h16v6H10v10z" /><path d="M10 10V4" />',
 "corner-apart": '<path d="M4 20V11h5v9z" /><path d="M11 4h9v6h-9z" />',
 "circle": '<circle cx="12" cy="12" r="9" />',
 "ellipse": '<ellipse cx="12" cy="12" rx="10" ry="6" />',
 "shell-closed": '<rect x="3" y="4" width="18" height="16" /><rect x="7" y="8" width="10" height="8" />',
 "shell-top": '<path d="M3 4v16h18V4" /><path d="M7 4v12h10V4" />',
 "shell-bottom": '<path d="M3 20V4h18v16" /><path d="M7 20V8h10v12" />',
 "shell-both": '<path d="M3 4v16M7 4v16M17 4v16M21 4v16" />',
 "mod-slice": '<rect x="5" y="3" width="14" height="5" /><rect x="5" y="10" width="14" height="5" /><rect x="5" y="17" width="14" height="4" />',
 "mod-taper": '<path d="M5 21h14L15 3H9z" />',
 "mod-twist": '<path d="M6 21h12M8 3h8" /><path d="M6 21 16 3M18 21 8 3" />',
 "mod-smooth": '<circle cx="12" cy="12" r="8" /><path d="M5 9c4 3 10 3 14 0" />',
 "mod-solidify": '<path d="M3 9l9-5 9 5-9 5z" /><path d="M3 9v5l9 5 9-5V9" />',
 # the status bar's drawing angle: lines from one point at fixed steps
 # drywall systems (Rigips): boards on both faces, a stud, wool (George 2026-12-09)
 "drywall-systems": '<path d="M2.5 3v18M5 3v18M19 3v18M21.5 3v18" /><path d="M10.5 5H8v14h2.5" /><path d="M13 5c2 1.2-2 2.3 0 3.5s-2 2.3 0 3.5-2 2.3 0 3.5-2 2.3 0 3.5" />',
 # a roof window (George 2026-12-16): a slope with a window lying in it,
 # its pivot axis across
 "roof-window": '<path d="M2 20 22 6" /><path d="M8 15.8 15 10.9 13.3 8.4 6.3 13.3z" /><path d="M7.15 14.55 14.15 9.65" stroke-dasharray="1.5 1.2" />',
 # a rooflight (George 2026-12-16): a flat roof, a kerb on it and a dome
 "rooflight": '<path d="M2 19h20" /><path d="M7 19v-4h10v4" /><path d="M6 15h12" /><path d="M7.5 15a4.5 4 0 0 1 9 0" />',
 # a dormer (George 2026-12-17): a roof seen from the front, a gable
 # dormer standing on it with its window
 "dormer": '<path d="M2 20h20l-4-12H6z" /><path d="M9 20v-6l3-3 3 3v6" /><path d="M10.5 15.5h3V19h-3z" />',
 # a sun tunnel (George 2026-12-17): a sloped roof, a tube down from it
 # to the ceiling and its ring there
 "sun-tunnel": '<path d="M2 8l20-4" /><path d="M10 6.4V19" /><path d="M14 5.6V19" /><path d="M2 19h20" /><path d="M8 21h8" />',
 # the roof soffit under trusses (George 2026-12-09): the roof, a bottom
 # chord, the sandwich wrapped round its end and underside
 "soffit": '<path d="M2 3l20 9.5" /><path d="M2 11h16" /><path d="M18 12v3H4" /><path d="M21.5 13.5V18.5H4" /><path d="M4 15v3.5" />',
 "angle-step": '<path d="M3 20h18" /><path d="M3 20 17.7 11.5" /><path d="M3 20 11 6.1" stroke-dasharray="2.2 1.8" /><path d="M10 20a7 7 0 0 0-.94-3.5" />',
}
out={}
for n in names:
    s=open(src+n+'.svg').read()
    s=re.sub(r'<!--.*?-->','',s,flags=re.S); inner=re.search(r'<svg[^>]*>(.*)</svg>', s, re.S).group(1)
    out[n]=re.sub(r'\s+',' ',inner).strip()
out.update(CUSTOM)
out.update(FINAL)
sys.stdout.write("// Icons from Lucide (https://lucide.dev), ISC License; see LICENSE-lucide.\n")
sys.stdout.write("window.ICONS = "+json.dumps(out, indent=0)+";\n")
