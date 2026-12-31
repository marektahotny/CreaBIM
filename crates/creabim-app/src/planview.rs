//! The 2D plan view: draws the generated plan of a level and hosts the
//! drawing tools. Edits made here are ordinary model edits, so the 3D view
//! and any other open view update at once.

use crate::app::memo::Later;
use crate::boxsel;
use crate::commands::Command;
use crate::handles::{self, PaneInput};
use crate::hoverpick::{self, Pane};
use crate::modal::{self, Flow, Modal, Mode, Outcome, PaneMap, Space, Stage};
use crate::outline::Next;
use crate::selection::Selection;
use crate::sketch::{level_below, Click, SketchDraft};
use crate::snaps::{self, SnapKind, Snapper};
use creabim_core::Workplane;
use creabim_core::{
    Dimension, Document, EditMesh, Element, ElementId, ElementKind, FreeMesh, HostPoint, Opening,
    OpeningKind, Slab, Tag, Transaction, View, ViewKind, Wall,
};
use creabim_geom::annotate::{self, dimension_geometry, tag_geometry};
use creabim_geom::annotation::TextLook;
use creabim_geom::SceneItem;
use creabim_geom::{paper, plan::Pen, section::Drawing, triangulate::triangulate, PlanItem};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use glam::{DVec2, DVec3};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Wall,
    Door,
    Window,
    /// A bare opening in a wall: a hole with no door or window.
    Opening,
    /// A niche (nika): a recess into a wall's face, the wall thinner there.
    Niche,
    Slab,
    /// A vertical hole through the slabs and roofs between two levels.
    Shaft,
    Mass,
    Section,
    Elevation,
    Dimension,
    Tag,
    Angle,
    Radius,
    Diameter,
    ArcLength,
    Note,
    /// A free text: a note without a leader, turned and sized as wanted.
    Text,
    /// A spot level or a level marker: the height of a point.
    SpotLevel,
    Sketch,
    Guide,
    Grid,
    Column,
    Beam,
    Roof,
    Stair,
    Railing,
    /// A lift with its shaft (výťah).
    Lift,
    /// A retaining wall on its footing (oporná stena).
    RetainingWall,
    /// A plot's fence: posts, a low wall, infill (oplotenie).
    Fence,
    /// A gate in a fence (brána, bránka).
    Gate,
    /// The outline of a building that stands there already (jestvujúca
    /// stavba), on the plot or next door.
    Existing,
    /// An escalator or a moving walkway (eskalátor).
    Escalator,
    /// A ramp: a sloping flight or several with landings (rampa).
    Ramp,
    /// A strip footing under a wall or a pad footing under a column.
    Footing,
    /// An eaves gutter traced along a roof's eave.
    Gutter,
    /// A downpipe clicked on a gutter.
    Downpipe,
    /// A soffit traced along a truss roof's eave (podhľad strechy).
    Soffit,
    /// A roof window set into a sloped roof face (strešné okno).
    RoofWindow,
    /// A rooflight on a kerb, set on a flat or low roof (strešný svetlík).
    Rooflight,
    /// A sun tunnel through a roof down to the ceiling (svetlovod).
    SunTunnel,
    /// A dormer on a sloped roof face (vikier).
    Dormer,
    /// A parapet's capping, clicked on the parapet wall.
    Capping,
    /// The flashing round a chimney, clicked on the chimney.
    ChimneyFlashing,
    /// A roof outlet, clicked on a flat roof.
    RoofOutlet,
    Level,
    Align,
    /// A piece of furniture or a fixture from the catalogue.
    Object,
    /// A plan outline pulled up into a solid.
    Extrusion,
    /// A profile carried along a wall or a path: copings, plinths, steps.
    Sweep,
    /// A solid that cuts what it meets.
    Void,
    /// The ground: a surface over an outline.
    Terrain,
    /// Paving, gravel, a driveway: hard landscape with a pattern.
    Paving,
    /// Trees and shrubs.
    Planting,
    Chimney,
    /// A room: click inside walls, or draw its outline.
    Room,
    /// A line that splits a room in two where there is no wall.
    RoomSeparator,
    /// Tiling on part of a room's walls: two clicks along them.
    Tiling,
    /// A ceiling under a room, or drawn.
    Ceiling,
    /// A box on a plan or section that makes a larger-scale detail view.
    Callout,
    /// A detail component: flashing, membrane, insulation, blocking...
    Detail,
    /// A pipe or duct of building services, in the system picked.
    Pipe,
    /// A drafted straight line in this view (PilonDesigner's Čiara).
    Line,
    /// A drafted line of straight segments, one after another.
    Polyline,
    /// A slope dimension: an arrow down a sloping line, its slope over it.
    Slope,
    /// A drafted arc through three points.
    Arc,
    /// A drafted smooth curve through the points clicked.
    Curve,
    /// A drafted circle or arc: its centre, its radius, then where it
    /// starts and ends (Kružnica, George 2026-12-11).
    Circle,
    /// A drafted point: a small cross whose middle snaps, for a dimension
    /// to it (Bod, George 2026-12-11).
    Point,
    /// A 2D fill (Výplň, George 2026-12-18): a closed outline hatched as
    /// a material, its area and perimeter written in it.
    Fill,
    /// An underfloor heating zone in a room: an edge zone, a place of
    /// reduced output or a hole, drawn as a polygon or a rectangle.
    UfhZone,
    /// A size line drawn by hand across pipes in a plan: each pipe it
    /// crosses slashed, their sizes written at its end (George
    /// 2026-11-30).
    PipeSizes,
    /// Measure: two clicks, the distance between them, its run across and
    /// up and its angle; nothing is added. On a sheet 1:1 in paper mm
    /// (George 2026-11-29), in plans and sections in the model's units
    /// (George 2026-12-08: "čisto len meranie").
    Measure,
    /// Trim/Extend to corner or to a reference, and Split, as in Revit
    /// (George 2026-12-06).
    Trim,
    /// A top/bottom edge level: a dot on a footing, wall, slab, beam or
    /// pipe in a plan, a leader to a box reading its top (H.H.) and
    /// bottom (S.H.) edges (George 2026-12-12).
    EdgeLevel,
}

impl Tool {
    pub const ALL: [Tool; 76] = [
        Tool::Select,
        Tool::Wall,
        Tool::Door,
        Tool::Window,
        Tool::Opening,
        Tool::Niche,
        Tool::Slab,
        Tool::Shaft,
        Tool::Mass,
        Tool::Column,
        Tool::Beam,
        Tool::Roof,
        Tool::Stair,
        Tool::Railing,
        Tool::Footing,
        Tool::Gutter,
        Tool::Downpipe,
        Tool::Soffit,
        Tool::RoofWindow,
        Tool::Rooflight,
        Tool::SunTunnel,
        Tool::Dormer,
        Tool::Capping,
        Tool::ChimneyFlashing,
        Tool::RoofOutlet,
        Tool::Pipe,
        Tool::Object,
        Tool::Extrusion,
        Tool::Sweep,
        Tool::Void,
        Tool::Terrain,
        Tool::Paving,
        Tool::Planting,
        Tool::Chimney,
        Tool::Room,
        Tool::RoomSeparator,
        Tool::Tiling,
        Tool::Ceiling,
        Tool::Section,
        Tool::Elevation,
        Tool::Callout,
        Tool::Dimension,
        Tool::Tag,
        Tool::Angle,
        Tool::Slope,
        Tool::Radius,
        Tool::Diameter,
        Tool::ArcLength,
        Tool::Note,
        Tool::Text,
        Tool::Line,
        Tool::Polyline,
        Tool::Arc,
        Tool::Curve,
        Tool::Detail,
        Tool::SpotLevel,
        Tool::Sketch,
        Tool::Guide,
        Tool::Grid,
        Tool::Level,
        Tool::Align,
        Tool::Trim,
        Tool::UfhZone,
        Tool::PipeSizes,
        Tool::Measure,
        // last, so the tools before it keep their numbers
        Tool::Circle,
        Tool::Point,
        Tool::EdgeLevel,
        Tool::Fill,
        Tool::Lift,
        Tool::Escalator,
        Tool::Ramp,
        Tool::RetainingWall,
        Tool::Fence,
        Tool::Gate,
        Tool::Existing,
    ];

    /// The tools that draw a path corner by corner, straight or in arcs.
    pub fn draws_path(self) -> bool {
        matches!(self, Tool::RetainingWall | Tool::Fence)
    }

    /// Dimensions, tags and notes: tools that annotate a view.
    pub fn is_annotation(self) -> bool {
        matches!(self, Tool::Dimension | Tool::Tag) || crate::annotate::is_tool(self)
    }

    pub fn label(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Measure => "Measure",
            Tool::Wall => "Wall",
            Tool::Door => "Door",
            Tool::Window => "Window",
            Tool::Opening => "Penetration",
            Tool::Niche => "Niche",
            Tool::Slab => "Slab",
            Tool::Shaft => "Shaft",
            Tool::Mass => "Mass",
            Tool::Section => "Section",
            Tool::Elevation => "Elevation",
            Tool::Dimension => "Dimension",
            Tool::Tag => "Tag",
            Tool::Angle => "Angle dimension",
            Tool::Slope => "Slope dimension",
            Tool::Line => "Line",
            Tool::Polyline => "Polyline",
            Tool::Arc => "Arc by three points",
            Tool::Curve => "Curve",
            Tool::Circle => "Circle by centre",
            Tool::Point => "Point",
            Tool::Fill => "Fill",
            Tool::Lift => "Elevator",
            Tool::Escalator => "Escalator",
            Tool::Ramp => "Ramp",
            Tool::RetainingWall => "Retaining wall",
            Tool::Fence => "Fence",
            Tool::Gate => "Gate in a fence",
            Tool::Existing => "Existing building",
            Tool::Radius => "Radius",
            Tool::Diameter => "Diameter",
            Tool::ArcLength => "Arc length",
            Tool::Note => "Note",
            Tool::Text => "Text",
            Tool::SpotLevel => "Spot level",
            Tool::EdgeLevel => "Top/bottom edge level",
            Tool::Sketch => "Sketch",
            Tool::Guide => "Guide",
            Tool::Grid => "Grid",
            Tool::Column => "Column",
            Tool::Beam => "Beam",
            Tool::Pipe => "Pipe",
            Tool::Roof => "Roof",
            Tool::Stair => "Stair",
            Tool::Railing => "Railing",
            Tool::Footing => "Footing",
            Tool::Gutter => "Gutter",
            Tool::Downpipe => "Downpipe",
            Tool::Soffit => "Roof soffit",
            Tool::RoofWindow => "Roof window",
            Tool::Rooflight => "Rooflight",
            Tool::SunTunnel => "Sun tunnel",
            Tool::Dormer => "Dormer",
            Tool::Capping => "Parapet capping",
            Tool::ChimneyFlashing => "Chimney flashing",
            Tool::RoofOutlet => "Roof outlet",
            Tool::Level => "Level",
            Tool::Align => "Align",
            Tool::Trim => "Trim/Extend",
            Tool::Object => "Object",
            Tool::Extrusion => "Extrusion",
            Tool::Sweep => "Sweep",
            Tool::Void => "Void",
            Tool::Terrain => "Terrain",
            Tool::Paving => "Hard landscape",
            Tool::Planting => "Planting",
            Tool::Chimney => "Chimney",
            Tool::Room => "Room",
            Tool::RoomSeparator => "Room separator",
            Tool::Tiling => "Tiling",
            Tool::Ceiling => "Ceiling",
            Tool::Callout => "Callout",
            Tool::Detail => "Detail component",
            Tool::UfhZone => "Underfloor heating zone",
            Tool::PipeSizes => "Pipe sizes",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Tool::Measure => "Click two points: the distance between them shows with its run across and up and its angle. Nothing is added to the drawing. On a sheet it is 1:1 in paper mm. Shift: level or plumb.",
            Tool::Select => "Click an element to select it. Drag a selected element to move it. M (Move) moves it by a base point; over a view, G moves it with the pointer, R rotates, S scales, Shift+D duplicates.",
            Tool::Wall => "Click to start, click again to place each wall. Esc or right-click ends the chain. Shift keeps it orthogonal.",
            Tool::Door => "Click on a wall to place a door.",
            Tool::Window => "Click on a wall to place a window.",
            Tool::Opening => "Click on a wall for a penetration through it (outline, cross, label P 300×300 sp. 300), or on a floor or ceiling slab for one through the slab (outline, broken line from corner to corner, label P 300×300). Pick the host and the shape in the top bar, the size in Properties.",
            Tool::Niche => "Click on a wall for a niche: a recess into its face, the wall thinner there. Width, height, depth, sill and the face (interior or exterior) in the top bar; doors and windows go into it as into the wall.",
            Tool::Shaft => "Draw the shaft's outline like a slab (1–8: the ways of drawing, as in the palette). It runs from this level to the one above, cutting every slab and roof in between.",
            Tool::Slab => "Click the slab's corners, then the first again or Enter. A draws arcs, L lines; Esc or right-click takes back a point, right-click again leaves. 1–8: the ways of drawing, as in the palette.",
            Tool::Mass => "A building in 3D: click a façade's two ends, then how deep it goes (or draw any outline). Its walls, roof and slope are set in the bar; its handles, or Enter, shape it afterwards.",
            Tool::Section => "Click two points for the section line. It looks to the left of the direction you draw.",
            Tool::Elevation => "Click two points for the elevation line, outside the building. It looks to the left of the direction you draw.",
            Tool::Dimension => "Click two points to measure, then click where the dimension line goes. Points snap to wall corners, door and window edges and levels, and stay attached to them.",
            Tool::Tag => "Click any element (a door, wall, roof, chimney, pipe...), then click where its tag goes. Shows in the options picks what it describes.",
            Tool::Angle => "Click two lines (wall faces, edges) for the angle between them, or click the corner and a point on each arm. Then click where the arc goes.",
            Tool::Slope => "Click a sloping line (a roof, a ramp, terrain, a pipe in a section) or two points on it, then the side the arrow goes. In a plan, click a pipe: its own fall is read and kept up to date; elsewhere click two points the way it falls, its slope is typed in the top bar.",
            Tool::Line => "Click the start and the end of a line; it is drawn in this view only, in the pen and line type picked in the top bar. Snaps to ends, middles and edges; Shift keeps it square; type a length and Enter.",
            Tool::Arc => "Click the arc's start, its end, then a point it passes through; it is drawn in this view only, in the pen and line type picked in the top bar. Points snap to ends, middles and edges.",
            Tool::Fill => "Click the corners of a fill (Shift keeps a side square, a typed length and Enter sets one); Enter, a double-click or the first corner again closes it. Its material (hatch and colour), background, outline and the area and perimeter it writes are in the top bar; drag the texts by their grips. Drawn in this view only.",
            Tool::Point => "Click where a point goes: a small cross, drawn in this view only in the pen picked in the top bar. Its middle snaps, so a dimension can be put to it; it follows the point when it is moved.",
            Tool::Circle => "Click the centre, then the radius (click, or type it and Enter), then where the arc starts and where it ends; it goes round the way the pointer goes, Space turns it. Enter or a click on its start makes a whole circle. Drawn in this view only, in the pen and line type picked in the top bar; points snap onto it.",
            Tool::Curve => "Click the points a smooth curve passes through (paths, beds, terrain edges); Enter, a double-click or a right-click finishes it, the first point again closes it. Pen and line type in the top bar; move its points later by their grips.",
            Tool::Polyline => "Click the points of a continuous line of straight segments; Enter, a double-click or a right-click finishes it, the first point again closes it. Shift keeps a segment square; type a length and Enter. Pen and line type in the top bar.",
            Tool::Radius => "Click an arc or circle, or three points on one. Then click where the dimension line goes.",
            Tool::Diameter => "Click an arc or circle, or three points on one. Then click where the dimension line goes.",
            Tool::ArcLength => "Click an arc, or its start, a point on it and its end. Then click where the dimension line goes.",
            Tool::EdgeLevel => "Click a footing, wall, slab, beam, column or pipe in a plan, then where its box goes: it writes the heights of its top edge (H.H.) and bottom edge (S.H.) and follows every change. Both, only the top or only the bottom, from ±0,000 or Bpv: in the top bar and Properties.",
            Tool::SpotLevel => "Click a point on a floor, slab or roof in a section or elevation, or on a slab in a plan (elsewhere in a plan it marks the plan's level), then click where its text goes. Its text pattern is in Properties.",
            Tool::Text => "Click where the text starts, then type it in Properties. Its size and angle are there too; drag it to move it, R turns it. Works in plans, sections, elevations and on sheets.",
            Tool::Note => "Click what the note points at, then where its text goes (turn Leader off to just click). Type its text in Properties. Works on sheets too.",
            Tool::Sketch => "Click the corners of a sketch on this level. Click the first corner to close it, Enter or right-click to leave it open, Esc to cancel. L, A and C draw lines, arcs and circles. Then E extrudes it.",
            Tool::Guide => "Click two points for a guide through them. Or click an edge, then click where its parallel guide goes. Everything snaps to guides.",
            Tool::Grid => "Click two points for a grid line. It goes in the active grid system (top bar) and takes its next label. Shift keeps it straight.",
            Tool::Column => "Click to place a column. It runs up to the next level; set its size in the top bar or Properties.",
            Tool::Beam => "Click the beam's start, then its end; keep clicking to chain beams. Its top sits at the top of the storey. Esc or right-click ends.",
            Tool::Pipe => "Click where the pipe starts, then each next point; keep clicking to go on. Pick its system, type and size in the bar. Drains fall by their system's slope. Esc or right-click ends.",
            Tool::Roof => "Draw the roof's outline like a slab (1–8: the ways of drawing, as in the palette). Pick Flat, Mono-pitch, Gable or Hip in the bar first.",
            Tool::Stair => "Click where the stair starts, then click the way it climbs; an L or a U turns where you click. It rises to the next level in equal risers.",
            Tool::Railing => "Click inside a stair to rail both its sides (near one side: only that side), or click the points of a path; click the last point again to finish.",
            Tool::Gutter => "Click along a roof's eave, corner by corner: the gutter hangs at the offsets set in the top bar. Click the last point again or press Enter to finish.",
            Tool::Escalator => "Click where the middle of its lower end goes, then the way it climbs. It goes up to the next level, as long as its inclination asks; a horizontal walkway ends where you click. The floors open for it. Pick its kind in the bar.",
            Tool::RetainingWall => "Click the wall's corners along the middle of its crown, straight or in arcs (the palette of ways); Enter or the last point again finishes it, C closes it up. Its footing, an L, runs back under the high ground: pick the side and the sizes in the bar.",
            Tool::Fence => "Click the fence's corners, straight or in arcs (the palette of ways); Enter or the last point again finishes it, C closes it up. Pick its kind and height in the bar: posts, a low wall, slabs, panels, mesh or boards. Gates are put in with the Gate tool.",
            Tool::Existing => "Outline a building that stands there already like a slab, corner by corner on the map, or as a rectangle. Pick in the bar whether it stands on the plot (counted in the built-up area) or next door (only shown). Both are in the site plan's legend.",
            Tool::Gate => "Click on a fence where the middle of the gate goes. Pick a pedestrian, two-leaf or sliding gate, its passage and the side it opens to in the bar; the rest is in the fence's Properties.",
            Tool::Ramp => "Click the middle of the ramp's lower end, then the way it climbs. It goes up to the next level (or the top in the bar) by its slope, split into flights with landings. Down from a porch: click its upper end first.",
            Tool::Lift => "Click where the middle of the elevator's shaft goes; Space turns it a quarter. It stops on every storey up to the highest one with walls, the floors open for it. Pick its kind, its doors and its shaft in the bar; the Properties set the doors of each stop, half-landings, the car, the pit and the machine room.",
            Tool::RoofWindow => "Click on a sloped roof face where the window's middle goes: it is set into the roof there, the build-up cut round it and lined. Pick its series, size and glazing in the bar; drag its edges to the next size.",
            Tool::SunTunnel => "Click on a roof where the sun tunnel's middle goes: its frame lies on the roofing (a sloped roof 15–60° or a flat one up to 15°), its tube runs down to the ceiling under it and the ceiling gets its ring's hole. Pick its kind and size in the bar.",
            Tool::Dormer => "Click on a sloped roof face where the middle of the dormer's front goes: its front wall, cheeks and roof are made and the main roof is cut open under it. Pick its kind and sizes in the bar.",
            Tool::Rooflight => "Click on a roof where the rooflight's middle goes: on a flat or low roof (up to 15°) it stands on its kerb there, the opening cut through the roof and lined. Pick its kind, size and glazing in the bar; drag its edges to the next size.",
            Tool::Soffit => "Click along a truss roof's eave, corner by corner: the soffit closes the overhang under the trusses' bottom chords and at their ends, and the trusses are shortened by its thickness. Click the first point to go all the way round, or the last point again (or Enter) to finish.",
            Tool::Downpipe => "Click on a gutter to put a downpipe there; move it to slide it along. The gutter falls to its downpipes, its high points midway between them.",
            Tool::Capping => "Click on a parapet wall: its capping is laid along its whole top on an OSB board and XPS in a fall towards the roof, with the corner strip at its inner foot.",
            Tool::ChimneyFlashing => "Click on a chimney where it comes through the roof: it is flashed all round.",
            Tool::RoofOutlet => "Click on a flat roof to put a roof outlet there; keep clicking for more.",
            Tool::Footing => "Showing footings while the tool is on. Strip: click a wall to put a strip footing under it, or draw strips on their own point by point as walls, Esc ending the chain. Pad: click a column to put a pad under it, or click anywhere for one on its own. Keep clicking for more, or drag a box over walls or columns for all of them at once. Pick Strip or Pad, and the size, in the top bar.",
            Tool::Level => "In a section or elevation, click where the level line starts (its height), then where it ends; its floor plan is made with it. In other views the Levels window opens to add, rename and move levels.",
            Tool::Trim => "Trim or extend walls, beams, pipes, ducts and grid lines as in Revit: To corner (click two, each on the part that stays), To a reference (click the reference, then each element) or Split (click where it is cut). Pipes keep their fall; two pipes at different heights get a vertical piece. Key X; Shift+X splits.",
            Tool::Align => "Click a reference line (a wall face, slab edge, guide or grid line), then the edge of what to align: it turns parallel and moves flush. In Extend mode a wall, beam or grid line end stretches to the reference instead; in Stretch mode the face moves and the rest stays. Centre lines (dashed purple) can be picked too, both ways. In 3D, click a face, edge, corner, centre line or grid line, then a face.",
            Tool::Object => "Click to place the object picked in the Catalogue window. Sinks, WCs, kitchen units, beds and sofas back onto the nearest wall; Space turns the next one a quarter.",
            Tool::Extrusion => "Draw the outline like a slab (1–8: the ways of drawing, as in the palette). It is pulled up from its base by its height, set in the bar: a chimney, a hearth, a pier. In the 3D view, draw it on any face: it stands square out of that face.",
            Tool::Sweep => "Click a wall to run the profile along its top (coping) or base (plinth); it follows the wall. Or click the points of a path, and the last one again to finish. Pick the profile and its sizes in the bar.",
            Tool::Void => "Draw the void's outline like a slab. It cuts every wall, slab, roof, site surface and extrusion it meets, between its base and height: a firebox, a hole through a floor. In the 3D view, draw it on any face, a sloped roof or a wall: it cuts square into that face, as deep as Depth on a face.",
            Tool::Terrain => "Draw the ground's outline like a slab. It starts flat at the level; add spot heights in Properties to shape it. Paving drawn inside it sits flush.",
            Tool::Paving => "Draw paving, gravel, a driveway or decking like a slab. Pick what in the bar; each has its own pattern and material.",
            Tool::Chimney => "Click where the chimney stands: a Schiedel chimney of the system and flue picked in the bar, its block turned by Rotation. Its outline and flue are the maker's; Properties changes them.",
            Tool::Planting => "Click to plant a tree, conifer, palm or shrub. Pick the form, canopy and height in the bar.",
            Tool::Room => "Click inside walls for a room that follows them (3, Fill room), or draw its outline (1 Polygon, 2 Rectangle, 4 From sketch) where no walls close it off. Its name, number and finishes are in Properties.",
            Tool::RoomSeparator => "Click two points for a line that splits a room in two where there is no wall, such as between a kitchen and a dining room.",
            Tool::Tiling => "Click where the tiling starts on a room's wall, then where it ends: it runs along the walls between, round corners too, such as over the kitchen's base cabinets. Set its height and how far above the floor it starts in the top bar.",
            Tool::Callout => "On a plan or section, click two corners of a box round what to detail: it becomes a detail view at the scale in the top bar, numbered in a bubble on this view.",
            Tool::Detail => "Pick what to draw in the top bar, then click its points; Enter, a double-click or a right-click finishes (the first point again closes a region). Esc keeps what is drawn. Detail components show in this view only.",
            Tool::UfhZone => "Draw an edge zone, a place of reduced output or a hole in a room with underfloor heating, as a polygon (1) or a rectangle (2). Pick which in the top bar; its spacing or how much less it gives in the Underfloor heating window.",
            Tool::PipeSizes => "Click on the first pipe, then where the line ends: every pipe the line crosses gets a slash, and its end the sizes of those pipes, each different one once (17x2,0iz, 40x3,7). They follow the pipes when their sizes change.",
            Tool::Ceiling => "Click inside a room for a ceiling over it that follows its walls (3, Fill room), or draw its outline (1 Polygon, 2 Rectangle, 4 From sketch). Set its height and thickness in the top bar or Properties.",
        }
    }

    /// Tools that draw an outline the way the Slab tool does.
    pub fn draws_outline(self) -> bool {
        matches!(
            self,
            Tool::Slab
                | Tool::Roof
                | Tool::Shaft
                | Tool::Extrusion
                | Tool::Void
                | Tool::Terrain
                | Tool::Paving
                | Tool::Existing
                | Tool::Mass
                | Tool::Room
                | Tool::Ceiling
                | Tool::UfhZone
        )
    }

    /// The hint for this tool in a section or elevation.
    fn section_hint(self) -> &'static str {
        match self {
            Tool::Select => "Click to select, Shift+click to add, drag on empty paper for a box. M moves by a base point, G with the pointer, R tilts, S scales, Shift+D duplicates.",
            Tool::Wall => "Click two points: the wall runs along the section line, as high as you draw it.",
            Tool::Slab => "Click two corners of the slab's edge. Its top snaps to the nearest level; it runs back as far as the walls.",
            Tool::Section => "Click where the new section cuts, then click on the side it should look towards.",
            Tool::Elevation => "Click where the new elevation stands, then click on the side it should look towards.",
            Tool::Dimension => "Click two points to measure, then click where the dimension line goes. Points snap to levels.",
            Tool::Guide => "Click two points for a guide on the section plane. It shows here, in 3D and in any section on the same plane.",
            Tool::Level => "Click where the new level line starts (it sets the height; it snaps to model points), then where it ends. Its floor plan is made with it.",
            Tool::Beam => "Steel or timber member (Statika tab): click its start and its end on the columns and beams seen, e.g. a bracing rod from a post's foot to the ring beam's corner. Its depth is taken from the member clicked.",
            Tool::Sketch => "Click the corners of a sketch on the section plane. Click the first corner to close it, Enter or right-click to leave it open. L, A and C draw lines, arcs and circles. Then E extrudes it.",
            t => t.hint(),
        }
    }
}

/// What kind of drawing the 2D pane is showing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PaneKind {
    /// A plan of a level: every drawing tool works here.
    Plan { level: ElementId },
    /// A section or elevation along `start` → `end`. Walls, doors, windows
    /// and masses can be drawn here too; drawing x runs along the line and
    /// y is height.
    Section { start: DVec2, end: DVec2 },
    /// A parallel 3D view: drag to orbit, click to select.
    Axonometric,
    /// A schedule drawn as a table: click a row to select its element.
    Schedule,
}

impl PaneKind {
    /// World plan position of a section drawing point on the section plane.
    fn section_point(start: DVec2, end: DVec2, p: DVec2) -> DVec2 {
        start + (end - start).normalize_or_zero() * p.x
    }
}

/// How a pane is shown: on its own, or inside a viewport on a sheet.
#[derive(Clone, Copy, Debug)]
pub struct PaneStyle {
    /// Background fill; `None` leaves what is behind (the sheet) visible.
    pub background: Option<Color32>,
    /// Metric grid and tool hint.
    pub decorations: bool,
    /// Fixed pan and zoom (centre, pixels per metre) instead of the view's own.
    pub camera: Option<(DVec2, f32)>,
    /// Drawing scale denominator, for hatch spacing and annotation sizes.
    pub scale: f64,
}

impl PaneStyle {
    /// Drawing units per paper millimetre.
    pub fn mm(&self) -> f64 {
        self.scale / 1000.0
    }
}

/// Which part of a selected section line is being dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Handle {
    Start,
    End,
    Line,
}

pub struct PlanState {
    /// The view a pane last handled input in: a section drawn in a
    /// structural plan is one of the structural drawings.
    pub in_view: Option<ElementId>,
    /// Pan and zoom per view: centre in drawing units, pixels per metre.
    pub cameras: HashMap<ElementId, (DVec2, f32)>,
    /// The drawing shown is older than the model: a worker builds the new
    /// one.
    pub drawing_behind: bool,
    /// While Divide is open: where it will divide (model lines; true: plans
    /// show it), and each part's size at its middle (MU38).
    pub divide_marks: Vec<(DVec3, DVec3, bool)>,
    pub divide_labels: Vec<(DVec3, String)>,
    /// The element a click would place, from the view the pointer is in
    /// (its view, or None for 3D): set as it is drawn there, and shown a
    /// frame later in every other view, so placing a mass in 3D shows it
    /// in the plans too (MU39).
    /// Keyed by the pane (two panes may show the same view; the 3D view
    /// is `usize::MAX`).
    pub ghost_now: Option<(Option<usize>, crate::ghost::Ghost)>,
    pub ghost_shared: Option<(Option<usize>, crate::ghost::Ghost)>,
    /// The pane being drawn now, while the areas draw theirs.
    pub pane_now: Option<usize>,
    /// Divide is making guides: its marks show as guides do (MU39).
    pub divide_guides: bool,
    /// While a point is asked for (a radial array's centre): the next
    /// click in a plan gives it, in model x and y (MU39).
    pub point_pick: bool,
    pub point_picked: Option<DVec2>,
    /// While a point is asked for: where the pointer is, and (when
    /// `point_lines`) the drawing's straight line under it, which a click
    /// takes instead of a point (Split's cutting line, MU39).
    pub point_hover: Option<DVec2>,
    /// The first point of a line being picked (Split's), for tracking.
    pub point_from: Option<DVec2>,
    pub point_lines: bool,
    pub point_line_picked: Option<(DVec2, DVec2)>,
    /// Lines and see-through planes a modifier being set shows in the
    /// views (its centre, its mirror plane, its cuts), in model space.
    pub mod_guides: crate::modguides::Guides,
    /// A view to show at its drawing scale on the next frame: 1 paper mm
    /// on 1 screen mm (A5-7, the view's More menu).
    pub zoom_to_scale: Option<ElementId>,
    /// Sheets show their rulers and guides, and snap to them (MU27).
    pub sheet_guides: bool,
    /// A note double-clicked on a sheet, to open in its editor (MU27).
    pub edit_note: Option<ElementId>,
    /// A second area showing the same view pans and zooms on its own
    /// (A4-4): the area being drawn when it does, and those cameras.
    pub area: Option<usize>,
    pub area_cameras: HashMap<(usize, ElementId), (DVec2, f32)>,
    /// Areas kept in step with the first area showing their view.
    pub linked_areas: std::collections::HashSet<usize>,
    /// What the pane under the pointer does, for the status bar.
    pub hint: Option<&'static str>,
    pub tool: Tool,
    /// First click of a two-click tool (wall start, slab corner).
    pub pending: Option<DVec2>,
    /// A member drawn in a section or elevation: how deep behind the
    /// section plane its first point lies (on the member clicked).
    pub pending_depth: Option<f64>,
    pub pending_depth_sure: bool,
    pub wall_thickness: f64,
    /// The line new walls are drawn along, and which side their exterior
    /// is on (the right of the direction drawn, or flipped its left).
    pub wall_location: creabim_core::LocationLine,
    pub wall_flip: bool,
    /// How walls and the sides of outlines are drawn, what is clicked of
    /// them, and the palette they are picked from.
    pub ways: crate::drawways::Ways,
    /// Section line handle being dragged, and the line when the drag began.
    drag: Option<(Handle, DVec2, DVec2, DVec2)>,
    /// Dimension being drawn: its points so far, attached and as drawn.
    dim: Vec<(HostPoint, DVec2)>,
    /// Element picked for a tag, waiting for the tag's position.
    tag_host: Option<ElementId>,
    /// Where on it the Tag tool was clicked: a long one's leader (a
    /// pipe's, a gutter's) points there.
    tag_at: DVec2,
    /// Tag or dimension being dragged: where the drag began and its offset then.
    /// With a stretch's number when it is that stretch's text of a
    /// dimension that is dragged, not its line.
    anno_drag: Option<(ElementId, DVec2, DVec2, Option<usize>)>,
    /// `anno_drag` is a drain fitting's label (R125/160, O160/125, 45°),
    /// kept in the view by its number among its pipe's, or a roof truss's
    /// reactions, by their number among the truss's.
    fitting_drag: bool,
    /// The surface finish whose number was last pressed in an elevation:
    /// the elevation and the finish's key (what Delete switches off).
    pub(crate) finish_pick: Option<(ElementId, String)>,
    /// That number being dragged: where the drag began. It is moved in the
    /// view when let go, an elevation being too long to draw each frame.
    finish_drag: Option<DVec2>,
    /// An underfloor heating zone picked in the plan, and its drag.
    pub ufh_zone_pick: crate::ufhzonedit::Picked,
    /// The other selected dimensions dragged along with `anno_drag`'s:
    /// each with its line's offset at the start and the way it moves.
    anno_group: Vec<(ElementId, f64, DVec2)>,
    /// A selected dimension's witness line whose far end is dragged: the
    /// dimension and the point's place in its points.
    witness_drag: Option<(ElementId, usize)>,
    /// The area whose drag holds `anno_drag`, `level_drag` or `drag`:
    /// another area, not dragged, must not end it (MU32: a dimension moved
    /// a step per drag).
    drag_owner: Option<egui::Id>,
    /// Angles, radii, arc lengths and notes being placed or dragged.
    pub anno: crate::annotate::Draft,
    /// A keyboard move, rotate or scale, in whichever pane started it.
    pub modal: Option<Modal>,
    /// A sketch being drawn, in whichever pane started it.
    pub sketch: Option<SketchDraft>,
    /// A handle or selected element being dragged in a plan or section.
    pub(crate) grip: Option<handles::Drag>,
    /// The element open in Edit mode (see [`crate::editmode`]): all its
    /// grips show, in every view.
    pub edit: Option<ElementId>,
    /// The corners and holes picked in Edit mode, in every view.
    pub grips: handles::GripSel,
    /// Snaps for each 2D view: built from its drawing without the listed
    /// elements, at a model revision.
    snaps: HashMap<ElementId, (u64, Vec<ElementId>, Snapper)>,
    /// A message for the status bar, taken by the app each frame.
    pub status: Option<String>,
    /// The edge a guide is drawn parallel to, picked by its first click.
    pub guide_edge: Option<(DVec2, DVec2)>,
    /// A slab outline being drawn, or a slab outline or wall path being
    /// redrawn.
    pub outline: Option<crate::outline::Outline>,
    /// How the Slab tool draws.
    pub slab_mode: crate::slabtool::SlabMode,
    /// What the underfloor heating zone tool draws.
    pub ufh_zone: crate::roomtool::UfhZone,
    /// A new slab thickness keeps the underside where it is (the top
    /// moves) instead of the top.
    pub slab_keep_bottom: bool,
    /// Where a box selection began, on screen.
    /// A box being dragged: where it started, and the area dragging it
    /// (two areas may show one view; only that one ends it, MU21).
    pub boxsel: Option<(Pos2, egui::Id)>,
    /// What rotate and scale turn about.
    pub pivot: modal::Pivot,
    /// What the Move tool last worked on: whole elements or a face.
    pub move_target: modal::Target,
    /// The pivot cursor, placed with Shift+right-click.
    pub cursor: Option<DVec3>,
    /// A move, rotate or scale picked from a button or menu, started by the
    /// next view the pointer is over: (mode, copy first).
    pub armed: Option<(Mode, bool)>,
    /// With [`Mode::Grip`] armed: the grip it drives (from the edge palette).
    pub armed_grip: Option<crate::handles::HandleKind>,
    /// With [`Mode::Offset`] armed: change the original, no copy (the edge
    /// palette's *Offset all*).
    pub in_place: bool,
    /// Commands picked from a view's right-click menu, run by the app, with
    /// the model point the menu was opened at.
    pub commands: Vec<(Command, Option<DVec3>)>,
    /// Where the right-click menu was opened, in the model.
    pub menu_at: Option<DVec3>,
    /// Menus are drawn by the web interface: a right-click asks for one at
    /// this point on screen instead of opening egui's.
    pub web_menus: bool,
    pub menu_request: Option<egui::Pos2>,
    /// Which snaps are on, in every pane and the 3D view.
    pub snap: snaps::SnapSettings,
    /// The grid system the Grid tool puts new lines in.
    pub grid_group: Option<ElementId>,
    /// A level being dragged in a section or elevation, and how far above
    /// the pointer its line was when the drag began.
    level_drag: Option<(ElementId, f64)>,
    /// Sizes for new columns, beams, roofs, stairs and railings, and a
    /// railing path being clicked.
    pub members: crate::memberstool::MemberSettings,
    /// Sizes for new extrusions, sweeps, voids and site elements, and a
    /// sweep path being clicked.
    pub parts: crate::partstool::PartSettings,
    /// The Level tool was used where level lines can't be drawn: the app
    /// opens the Levels window instead.
    pub want_levels: bool,
    /// What the Object tool places.
    pub objects: crate::objecttool::ObjectSettings,
    /// The Object tool was used with nothing picked: the app opens the
    /// Catalogue window.
    pub want_catalogue: bool,
    /// Walls or columns a box dragged with the Footing tool took: the app
    /// puts footings under them all, in one step.
    pub want_footings: Vec<ElementId>,
    /// A box selection just made: the app offers Keep only… while the
    /// selection is still what the box took.
    pub boxed: bool,
    /// Elements shown as if selected without being so (a type's instances,
    /// from its Show in model), and whether the rest is drawn faint.
    pub spotlight: Vec<ElementId>,
    pub spotlight_ghost: bool,
    /// Members that do not satisfy a statics check, drawn red (Statika ›
    /// Zvýrazniť nevyhovujúce prvky).
    pub failing: std::collections::HashSet<ElementId>,
    /// The points clicked so far for a chain of walls (or beams, grid
    /// lines...), on a level, for alignment tracking.
    pub chain: (Option<ElementId>, Vec<DVec2>),
    /// Points the pointer rested on while drawing in a view, tracked like
    /// the shape's own points, and the point it is resting on (since when).
    rested: (Option<ElementId>, Vec<DVec2>),
    rest: Option<(DVec2, f64)>,
    /// Snap references in each view: points and edges the pointer rested
    /// on, that temporary guide lines run from. They stay while you work,
    /// until rested on again, cleared (Esc with nothing to cancel), or kept.
    pub refs: HashMap<ElementId, Vec<snaps::Reference>>,
    /// When each view's references were last picked or followed: they go
    /// after [`REF_FADE`] seconds unused, so none linger until Esc.
    refs_used: HashMap<ElementId, f64>,
    /// Edges the pointer ran over lately while drawing, and the view they
    /// are in: the line being drawn snaps parallel to each, its helper
    /// line shown (George 2026-12-18), with no rest on them needed.
    pub par_edges: (Option<ElementId>, Vec<(DVec2, DVec2)>),
    /// What the pointer is resting on for a reference: since when, and
    /// whether that rest has already picked (or dropped) it.
    ref_rest: Option<(snaps::Reference, f64, bool)>,
    /// Angled guides every this many degrees through references and the
    /// start point; 0 for none.
    pub guide_step: f64,
    /// The drawing angle (the status bar's), degrees, 0 off: see
    /// [`crate::snaps::current_angle`].
    pub angle_step: f64,
    /// The temporary guide under the pointer in the pane it is over, in
    /// that pane's drawing: what K keeps as a guide.
    pub hover_guide: Option<(ElementId, snaps::TempGuide)>,
    /// The Dimension tool's axis; none picks it from where the line goes.
    pub dim_axis: Option<creabim_core::DimAxis>,
    /// Continuous dimensions (MU23 board): each click after the first
    /// dimension adds the next on the same line.
    pub dim_chain: bool,
    /// New linear dimensions have short witness lines.
    pub dim_short: bool,
    /// The next click on a line in a plan turns the project so that the
    /// line is level or upright (project north by a line).
    pub north_pick: bool,
    /// The next click on a line in this view turns the view (not the
    /// model) so that the line lies level or upright on screen and paper.
    pub turn_pick: Option<ElementId>,
    /// Placing the building on the site: `Some(None)` waits for the side
    /// of the place drawn on the map (its corner, the way it runs),
    /// `Some(Some(..))` for the building's matching side.
    pub place_pick: Option<Option<(DVec2, DVec2)>>,
    /// Placing the building exactly: the lines picked so far (the side
    /// boundary, the building's side along it, the rear boundary).
    pub place_exact: Option<Vec<(DVec2, DVec2)>>,
    /// Setting the building on the plot by one of its points.
    pub place_point: Option<crate::placepoint::PlacePoint>,
    /// Metres from the side boundary and from the rear one.
    pub place_dist: [f64; 2],
    /// A dimension's number being typed over.
    pub dim_edit: Option<DimEdit>,
    /// What was selected before the last click: a double-click on a
    /// dimension's number moves that one of its two ends.
    pub dim_edit_prefer: Vec<ElementId>,
    /// The line a chain runs on: its axis and a point on it.
    pub chain_line: Option<(creabim_core::DimAxis, DVec2)>,
    /// The chain being drawn: each further click adds a point to it.
    pub chain_dim: Option<ElementId>,
    /// Doors and windows are tagged in the plans as they are placed.
    pub tag_new: bool,
    /// Rows of dimensions land on steps of this many paper mm from what
    /// they measure (0: free).
    pub dim_step_mm: f64,
    /// The spacing typed for that, kept while it is off.
    pub dim_step_size: f64,
    /// The axis a dimension is held to while Shift is down.
    dim_lock: Option<creabim_core::DimAxis>,
    /// The Align tool's picks so far.
    pub align: crate::aligntool::AlignState,
    /// The Trim/Extend tool's picks.
    pub trim: crate::trimtool::TrimState,
    /// What the pointer is over before a click, and what else is under it.
    pub hover: Option<crate::hoverpick::HoverPick>,
    /// The drawing views seen in X-ray while working: what holds others
    /// see-through, what is inside them drawn and picked first.
    pub xray: HashSet<ElementId>,
    /// Each view's model as its view rays pick from, with the revision it
    /// was built at.
    pick_scenes: HashMap<ElementId, Later<u64, Arc<Vec<SceneItem>>>>,
    /// The window, when work may go to a worker (none in tests).
    pub workers: Option<egui::Context>,
    /// Each 3D view's frame and snaps for the Align tool, with the
    /// revision they were made at.
    axo_snaps: HashMap<ElementId, (u64, Arc<(creabim_geom::section::AxoFrame, Snapper)>)>,
    /// Each plan's and section's centre lines for the Align tool, with the
    /// revision they were made at.
    centre_lines: HashMap<ElementId, (u64, Arc<Vec<crate::aligntool::CentreLine>>)>,
    /// The type each tool draws new elements as.
    pub types: HashMap<creabim_core::TypeCategory, ElementId>,
    /// What the Detail and Callout tools draw, and the Detail tool's
    /// points so far.
    pub details: crate::detailtool::DetailSettings,
    /// A view made in a pane that the app should open: a new detail view.
    pub want_view: Option<ElementId>,
    /// Frame the selection in this view the next time it is drawn (the
    /// take-off's Show in plan).
    pub frame_selection_in: Option<ElementId>,
    /// The Snap menu's Custom step being typed.
    pub step_prompt: Option<String>,
    /// The tracker's typed length and angle while a line is drawn (2.10).
    pub tracker: crate::tracker::Tracker,
    /// The dimensions from what is being drawn to the construction beside
    /// it, and what is typed into them (George 2026-12-07).
    pub draw_dims: crate::drawdims::DrawDims,
    /// The temporary dimension being typed into (2.10 part 3).
    pub temp: crate::tempdims::TempState,
    /// The host a host tool's click goes on, as the pointer shows it, and
    /// how many times Tab has moved past the first (A3-2).
    /// What each view shows traced under it (MU18): the viewer's, never
    /// saved in the project.
    /// What the project's references show, read (Trace & Reference v2).
    pub ref_cache: crate::trace::RefCache,
    /// The last distance measured with Measure, in that view: shown until
    /// the next click or another tool.
    pub measured: Option<(ElementId, DVec2, DVec2)>,
    /// Scale by two points: the reference being scaled and the point
    /// picked on it so far (the base point); with the second, `stretch`
    /// follows the pointer (George, 2026-11-29).
    pub calibrate: Option<(ElementId, Vec<DVec2>)>,
    /// Both points picked: the reference stretching with the pointer
    /// until a click or a typed distance.
    pub stretch: Option<crate::refscale::RefStretch>,
    /// The pointer clicked in the view while stretching: keep it so.
    pub stretch_click: bool,
    /// The tool options' Close button was pressed (A5-3).
    pub close_outline: bool,
    /// Align (MU23): the reference, and the points picked so far (two on
    /// it, then two on what it lines up with).
    pub align_ref: Option<(ElementId, Vec<DVec2>)>,
    /// Align's four points, picked, for the app to apply.
    pub aligned: Option<(ElementId, [DVec2; 4])>,
    /// Clip: a reference whose clip is being picked, and its first corner.
    pub clip_ref: Option<(ElementId, Vec<DVec2>)>,
    /// Its two corners picked, for the app to set.
    pub clipped: Option<(ElementId, DVec2, DVec2)>,
    /// Picture or DXF files dropped on a view, and where (MU23).
    pub dropped: Vec<(ElementId, DVec2, std::path::PathBuf)>,
    /// Temporary dimensions muted (MU21): none shown, none clicked.
    pub temp_dims_off: bool,
    /// What temporary dimensions measure walls from: their core's faces
    /// unless set otherwise (PilonDesigner).
    pub temp_ref: creabim_core::walls::WallRef,
    /// Sections show the floor plans' ranges: each plan's cut and view
    /// depth as a band, dragged by their grips (MU34 A1).
    pub plan_ranges: bool,
    /// A plan's range line being dragged in a section: the plan, its cut
    /// (else its view depth), its level's height.
    range_drag: Option<(ElementId, RangeGrip, f64)>,
    /// Each section's plan-range band ends, in its drawing (MU36).
    range_ends: HashMap<ElementId, (f64, f64)>,
    /// A plan range line clicked, its height being typed: the plan, its
    /// cut (else its depth), its level, where.
    range_edit: Option<(ElementId, bool, f64, Pos2)>,
    /// The plan whose range a section reads out last (MU35).
    range_focus: Option<ElementId>,
    pub host_pick: Option<ElementId>,
    pub host_cycle: usize,
    /// A footing was just placed on a host: the status bar offers the
    /// Foundation plan.
    pub footing_placed: bool,
    /// What a Fill room click would fill, under the pointer.
    pub fill_look: Option<crate::fillpreview::Cached>,
    /// The element Alt+click picked up: new elements its tool draws take
    /// its parameters (see [`crate::pickup`]).
    pub picked: Option<crate::pickup::Picked>,
    /// Alt+click just picked one up: the app shows its tool's tab.
    pub picked_now: bool,
}

impl PlanState {
    /// `e`, made an instance of the type its tool draws (if there is one
    /// and it fits).
    pub fn typed(&self, model: &creabim_core::Model, mut e: Element) -> Element {
        let t = creabim_core::TypeCategory::of(&e.kind).and_then(|c| self.types.get(&c));
        if let Some(t) = t {
            creabim_core::types::stamp(model, &mut e, *t);
            // picking a type sets the tool's location line to the type's;
            // one chosen in the bar since is the wall's own, with the type
            if let (ElementKind::Wall(w), Some(r)) = (&mut e.kind, &mut e.of_type) {
                if w.location != self.wall_location {
                    w.location = self.wall_location;
                    r.overrides.push(creabim_core::types::Param::Location);
                }
            }
        }
        e
    }
}

impl Default for PlanState {
    fn default() -> Self {
        Self {
            in_view: None,
            cameras: HashMap::new(),
            drawing_behind: false,
            divide_marks: vec![],
            divide_labels: vec![],
            divide_guides: false,
            ghost_now: None,
            ghost_shared: None,
            pane_now: None,
            point_pick: false,
            point_picked: None,
            point_hover: None,
            point_from: None,
            point_lines: false,
            point_line_picked: None,
            mod_guides: Default::default(),
            zoom_to_scale: None,
            edit_note: None,
            sheet_guides: false,
            area: None,
            area_cameras: HashMap::new(),
            linked_areas: Default::default(),
            hint: None,
            tool: Tool::Select,
            pending: None,
            pending_depth: None,
            pending_depth_sure: false,
            wall_thickness: 0.2,
            wall_location: Default::default(),
            wall_flip: false,
            ways: Default::default(),
            drag: None,
            dim: vec![],
            tag_host: None,
            tag_at: DVec2::ZERO,
            anno_drag: None,
            fitting_drag: false,
            finish_pick: None,
            finish_drag: None,
            ufh_zone_pick: Default::default(),
            witness_drag: None,
            anno_group: vec![],
            drag_owner: None,
            anno: Default::default(),
            modal: None,
            sketch: None,
            grip: None,
            edit: None,
            grips: Default::default(),
            snaps: HashMap::new(),
            status: None,
            guide_edge: None,
            outline: None,
            slab_mode: Default::default(),
            ufh_zone: Default::default(),
            slab_keep_bottom: false,
            boxsel: None,
            pivot: modal::Pivot::default(),
            move_target: modal::Target::default(),
            cursor: None,
            armed: None,
            armed_grip: None,
            in_place: false,
            commands: vec![],
            menu_at: None,
            web_menus: false,
            menu_request: None,
            snap: snaps::SnapSettings::default(),
            grid_group: None,
            level_drag: None,
            members: Default::default(),
            parts: Default::default(),
            want_levels: false,
            objects: Default::default(),
            want_catalogue: false,
            want_footings: vec![],
            refs_used: HashMap::new(),
            par_edges: (None, vec![]),
            boxed: false,
            spotlight: vec![],
            failing: Default::default(),
            spotlight_ghost: false,
            chain: (None, vec![]),
            rested: (None, vec![]),
            rest: None,
            refs: HashMap::new(),
            ref_rest: None,
            guide_step: 45.0,
            angle_step: 0.0,
            hover_guide: None,
            dim_axis: None,
            dim_chain: true,
            dim_short: false,
            north_pick: false,
            turn_pick: None,
            place_pick: None,
            place_exact: None,
            place_point: None,
            place_dist: [2.0, 5.0],
            dim_edit: None,
            dim_edit_prefer: Vec::new(),
            chain_line: None,
            chain_dim: None,
            tag_new: true,
            dim_step_mm: 0.0,
            dim_step_size: 7.0,
            dim_lock: None,
            align: Default::default(),
            trim: Default::default(),
            hover: None,
            xray: HashSet::new(),
            pick_scenes: HashMap::new(),
            workers: None,
            axo_snaps: HashMap::new(),
            centre_lines: HashMap::new(),
            types: HashMap::new(),
            details: Default::default(),
            want_view: None,
            frame_selection_in: None,
            step_prompt: None,
            temp: Default::default(),
            tracker: Default::default(),
            draw_dims: Default::default(),
            ref_cache: Default::default(),
            measured: None,
            calibrate: None,
            stretch: None,
            stretch_click: false,
            close_outline: false,
            align_ref: None,
            aligned: None,
            clip_ref: None,
            clipped: None,
            dropped: vec![],
            temp_dims_off: false,
            temp_ref: Default::default(),
            plan_ranges: false,
            range_drag: None,
            range_ends: HashMap::new(),
            range_edit: None,
            range_focus: None,
            host_pick: None,
            host_cycle: 0,
            footing_placed: false,
            fill_look: None,
            picked: None,
            picked_now: false,
        }
    }
}

impl PlanState {
    /// The angled guides' step: the drawing angle's when it is on (its
    /// guides run at the angles a line can go), else the guides' own.
    pub fn guide_angle(&self) -> f64 {
        if self.angle_step > 0.0 {
            self.angle_step
        } else {
            self.guide_step
        }
    }

    /// Rebuild every view's snaps on their next draw (a snap setting
    /// that changes what is snapped to).
    pub fn forget_snaps(&mut self) {
        self.snaps.clear();
    }

    /// Go on with dimension `id` as a chain: each Dimension tool click adds
    /// a point to it or takes one out.
    pub fn continue_chain(&mut self, id: ElementId, start: (HostPoint, DVec2)) {
        self.cancel();
        self.chain_dim = Some(id);
        self.dim = vec![start];
    }

    /// Drop any half-finished tool input.
    pub fn cancel(&mut self) {
        self.pending = None;
        self.ways.reset();
        self.dim.clear();
        self.chain_line = None;
        self.chain_dim = None;
        self.anno.clear();
        self.tag_host = None;
        self.sketch = None;
        self.guide_edge = None;
        self.outline = None;
        self.members.path.clear();
        self.members.retaining.path = Default::default();
        self.members.fence.path = Default::default();
        self.members.flashing.trace.clear();
        self.members.flashing.roof = None;
        self.parts.path.clear();
        self.chain.1.clear();
        self.rested.1.clear();
        self.align.clear();
        self.trim.clear();
        self.members.pipe.edit_first = None;
        self.details.path.clear();
        self.temp = Default::default();
    }

    /// Is a tool part way through, with clicks to undo?
    pub fn has_input(&self) -> bool {
        self.pending.is_some()
            || self.ways.has_input()
            || self.members.pipe.edit_first.is_some()
            || self.trim.has_input()
            || !self.dim.is_empty()
            || self.anno.has_input()
            || self.tag_host.is_some()
            || self.sketch.is_some()
            || self.guide_edge.is_some()
            || self.outline.is_some()
            || self.armed.is_some()
            || !self.members.path.is_empty()
            || !self.members.flashing.trace.is_empty()
            || self.align.has_input()
            || !self.details.path.is_empty()
    }

    /// Drop every snap reference, and the guides they make.
    pub fn clear_references(&mut self) -> usize {
        let n = self.refs.values().map(Vec::len).sum();
        self.refs.clear();
        self.ref_rest = None;
        n
    }

    /// Esc or right-click: drop what the tool has so far, or else leave the
    /// tool for Select. False when there was nothing to step back from.
    pub fn step_back(&mut self) -> bool {
        if self.has_input() {
            self.cancel();
            self.armed = None;
            self.status = Some("Cancelled. Right-click or Esc again to leave the tool.".into());
            true
        } else if self.clear_references() > 0 {
            self.status = Some("Guide lines cleared. Esc again leaves the tool.".into());
            true
        } else if self.edit.is_some() && !self.grips.is_empty() {
            self.grips.clear();
            self.status = Some("Nothing picked. Tab finishes editing.".into());
            true
        } else if self.edit.is_some() {
            // Esc never leaves Edit mode, as Blender's: Tab does (MU39)
            self.status = Some("Still editing: Tab finishes.".into());
            true
        } else if self.tool != Tool::Select {
            self.tool = Tool::Select;
            self.status = Some("Back to Select.".into());
            true
        } else {
            false
        }
    }

    /// Esc: the command under way is dropped whole, its clicks and the
    /// tool, back to Select in one press (a right-click still steps back
    /// one thing at a time). Edit mode keeps its own steps. False when
    /// there was nothing to drop.
    pub fn escape(&mut self) -> bool {
        if self.edit.is_some() {
            return self.step_back();
        }
        let input = self.has_input();
        if input {
            self.cancel();
            self.armed = None;
        }
        let guides = self.clear_references() > 0;
        let tool = self.tool != Tool::Select;
        if tool {
            self.tool = Tool::Select;
        }
        if input || guides || tool {
            self.status = Some("Cancelled.".into());
        }
        input || guides || tool
    }

    /// Is a grip being dragged in a plan or section?
    pub fn gripping(&self) -> bool {
        self.grip.is_some()
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
            || !self.dim.is_empty()
            || self.anno.has_input()
            || self.tag_host.is_some()
            || self.sketch.is_some()
            || self.modal.is_some()
            || !self.details.path.is_empty()
            || self.temp.editing.is_some()
            || self.temp.angle.is_some()
    }
}

/// Esc pressed, for the first view that asks this frame: with several
/// views open, one press is one step (the command, then the selection),
/// never both. Not while a text field has the keyboard.
pub fn esc_once(ctx: &egui::Context) -> bool {
    if !ctx.input(|i| i.key_pressed(egui::Key::Escape)) || ctx.egui_wants_keyboard_input() {
        return false;
    }
    let id = egui::Id::new("esc.once");
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        let fresh = d.get_temp::<u64>(id) != Some(frame);
        d.insert_temp(id, frame);
        fresh
    })
}

/// The flip controls of the one door or window selected in a plan,
/// clicked as Revit's: a double arrow along the wall beside it hinges a
/// door on its other jamb, one across the wall turns its swing (a
/// window's outside) to the wall's other face. The edit's message.
fn flip_arrows(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    xf: &Xf,
    doc: &mut Document,
    selection: &Selection,
) -> Option<String> {
    let id = selection.active?;
    if selection.all().len() != 1 {
        return None;
    }
    let ElementKind::Opening(o) = &doc.model().get(id)?.kind else {
        return None;
    };
    if o.kind == creabim_core::OpeningKind::Hole {
        return None;
    }
    let ElementKind::Wall(w) = &doc.model().get(o.host)?.kind else {
        return None;
    };
    let door = o.kind == creabim_core::OpeningKind::Door;
    let niche = o.is_niche();
    let mid = o.offset + o.width / 2.0;
    let t = w.tangent_at(mid).normalize_or_zero();
    let n = t.perp();
    // the side it opens to (a window's outside)
    let side = if o.faces_left(w) { 1.0 } else { -1.0 };
    let reach = w.thickness / 2.0;
    let centre = xf.to_screen(w.place(mid, 0.0));
    let to = |v: DVec2| {
        let d = xf.to_screen(w.place(mid, 0.0) + v) - centre;
        d.normalized()
    };
    let (ts, ns) = (to(t), to(n * side));
    // past the wall's face away from the side it opens to, clear of its
    // swing and its tag
    let wall_px = (reach as f32 * xf.scale).max(6.0);
    let base = centre - ns * (wall_px + 18.0);
    let mut spots: Vec<(Pos2, Vec2, bool)> = vec![(base, ns, false)];
    if door {
        spots.push((base + ts * 26.0, ts, true));
    }
    let ink = egui::Color32::from_rgb(59, 130, 246);
    let mut msg = None;
    for (i, (at, dir, hand)) in spots.into_iter().enumerate() {
        let r = Rect::from_center_size(at, Vec2::splat(22.0));
        let resp = ui
            .interact(r, egui::Id::new(("flip_arrow", id, i)), egui::Sense::click())
            .on_hover_text(crate::i18n::t(if hand {
                "Hinge it on the other jamb (Shift+Space)."
            } else if niche {
                "Move the niche into the wall's other face (Space)."
            } else if door {
                "Open it to the other side of the wall (Space)."
            } else {
                "Turn it round in its wall: its sill board and frame move to the other face (Space)."
            }));
        let lit = resp.hovered();
        painter.circle(
            at,
            10.0,
            if lit { ink } else { egui::Color32::WHITE },
            Stroke::new(1.2, ink),
        );
        let fg = if lit { egui::Color32::WHITE } else { ink };
        // a double arrow along `dir`
        let (a, b) = (at - dir * 6.5, at + dir * 6.5);
        let st = Stroke::new(1.6, fg);
        painter.line_segment([a, b], st);
        let q = dir.rot90();
        for (tip, back) in [(b, -dir), (a, dir)] {
            painter.line_segment([tip, tip + (back + q) * 3.5], st);
            painter.line_segment([tip, tip + (back - q) * 3.5], st);
        }
        if resp.clicked() {
            let (label, done) = match (door, hand) {
                _ if niche => ("Flip niche", "Niche moved into the wall's other face."),
                (_, true) => ("Flip door hand", "Door hinged on its other jamb."),
                (true, false) => ("Flip door swing", "Door opens to the other side."),
                (false, false) => ("Flip window", "Window turned round in its wall."),
            };
            let r = doc.edit(id, label, |e| {
                if let ElementKind::Opening(o) = &mut e.kind {
                    if hand {
                        creabim_core::walls::flip_hand(o);
                    } else {
                        creabim_core::walls::flip_facing(o);
                    }
                }
            });
            msg = Some(match r {
                Ok(()) => crate::i18n::t(done).to_string(),
                Err(e) => e.to_string(),
            });
        }
    }
    msg
}

/// A view's turn, degrees anticlockwise, after which the line `a`–`b`
/// (model points) lies level or upright on screen: the nearest such.
pub fn turn_to_line(now: f64, a: DVec2, b: DVec2) -> f64 {
    let th = (b - a).to_angle().to_degrees() + now;
    let by = (th / 90.0).round() * 90.0 - th;
    let t = ((now + by + 180.0).rem_euclid(360.0) - 180.0) * 1e9;
    t.round() / 1e9
}

/// Turn `view` to `degrees` anticlockwise (folded to -180..180).
pub fn set_view_turn(
    doc: &mut Document,
    view: ElementId,
    degrees: f64,
) -> Result<(), creabim_core::ModelError> {
    let t = (degrees + 180.0).rem_euclid(360.0) - 180.0;
    let t = if (t + 180.0).abs() < 1e-9 { 180.0 } else { t };
    doc.edit(view, "Turn view", |e| {
        if let ElementKind::View(v) = &mut e.kind {
            v.turn = if t.abs() < 1e-9 { 0.0 } else { t };
        }
    })
}

pub struct Xf {
    pub rect: Rect,
    pub center: DVec2,
    pub scale: f32,
    /// How far the drawing is turned on screen, radians anticlockwise:
    /// a turned site plan ([`creabim_core::View::turn`]). `center` and
    /// every point given or returned stay in the model's own frame.
    pub turn: f64,
}

impl Xf {
    /// The same view unturned, for drawing an item already turned on
    /// paper ([`creabim_geom::turn`]): its centre turned with it.
    pub fn unturned(&self) -> Xf {
        Xf {
            rect: self.rect,
            center: DVec2::from_angle(self.turn).rotate(self.center),
            scale: self.scale,
            turn: 0.0,
        }
    }

    pub fn to_screen(&self, p: DVec2) -> Pos2 {
        let d = p - self.center;
        let d = if self.turn == 0.0 {
            d
        } else {
            DVec2::from_angle(self.turn).rotate(d)
        };
        let d = d.as_vec2() * self.scale;
        self.rect.center() + Vec2::new(d.x, -d.y)
    }

    pub fn to_world(&self, p: Pos2) -> DVec2 {
        self.center + self.unturn(self.screen_delta(p - self.rect.center()))
    }

    /// A move on screen as a move in the drawing's (turned) frame, metres.
    pub fn screen_delta(&self, d: Vec2) -> DVec2 {
        let d = d / self.scale;
        DVec2::new(d.x as f64, -d.y as f64)
    }

    /// A direction in the turned frame of the screen back in the model's.
    pub fn unturn(&self, v: DVec2) -> DVec2 {
        if self.turn == 0.0 {
            v
        } else {
            DVec2::from_angle(-self.turn).rotate(v)
        }
    }

    /// The model area the pane shows: the corners of its rect.
    pub fn world_bounds(&self) -> (DVec2, DVec2) {
        let r = self.rect;
        let c = [
            r.left_top(),
            r.right_top(),
            r.left_bottom(),
            r.right_bottom(),
        ]
        .map(|p| self.to_world(p));
        let lo = c.iter().fold(c[0], |a, b| a.min(*b));
        let hi = c.iter().fold(c[0], |a, b| a.max(*b));
        (lo, hi)
    }
}

/// Show a view's drawing in `rect`. Returns a status message when an edit fails.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    rect: Rect,
    doc: &mut Document,
    view: ElementId,
    kind: PaneKind,
    plan: &Drawing,
    state: &mut PlanState,
    selection: &mut Selection,
    style: PaneStyle,
) -> Option<String> {
    let out = show_pane(ui, rect, doc, view, kind, plan, state, selection, style);
    if style.decorations && matches!(kind, PaneKind::Plan { .. }) {
        north_mark(ui, rect, doc.model(), view);
    }
    work_cursor(ui, rect, state);
    out
}

/// Where north is, at the top right of a plan beside its zoom buttons
/// (George, 2026-11-20): true north turned as the view is turned. Not
/// printed; a sheet's own north arrow is a paper mark.
fn north_mark(ui: &egui::Ui, rect: Rect, model: &creabim_core::Model, view: ElementId) {
    if rect.width() < 260.0 || rect.height() < 120.0 {
        return;
    }
    let north = model.project_info().map_or(0.0, |(_, p)| p.true_north)
        + creabim_geom::turn::view_turn(model, view);
    let c = egui::pos2(rect.right() - 74.0, rect.top() + 40.0);
    let r = 15.0_f32;
    // degrees anticlockwise from up, on a screen whose y runs down
    let a = north.to_radians() as f32;
    let up = egui::vec2(-a.sin(), -a.cos());
    let side = egui::vec2(up.y, -up.x);
    let p = crate::theme::Palette::of(ui.ctx());
    let ink = p.text.gamma_multiply(0.8);
    let painter = ui.painter_at(rect);
    painter.circle_stroke(c, r, Stroke::new(1.0, ink.gamma_multiply(0.6)));
    let tip = c + up * r;
    let tail = c - up * r * 0.7;
    // a kite: its left half filled, as on drawings
    painter.add(egui::Shape::convex_polygon(
        vec![tip, c - side * r * 0.42 - up * r * 0.25, tail],
        ink,
        Stroke::NONE,
    ));
    painter.add(egui::Shape::closed_line(
        vec![
            tip,
            c - side * r * 0.42 - up * r * 0.25,
            tail,
            c + side * r * 0.42 - up * r * 0.25,
        ],
        Stroke::new(1.0, ink),
    ));
    painter.text(
        c + up * (r + 9.0),
        egui::Align2::CENTER_CENTER,
        crate::i18n::t("N"),
        egui::FontId::proportional(12.0),
        ink,
    );
}

/// The working cursor (PilonDesigner, as Revit): while a tool draws or a
/// point is asked for, a small cross about 33 px across, light with a
/// dark edge so it reads on any drawing, in place of the system pointer.
fn work_cursor(ui: &egui::Ui, rect: Rect, state: &PlanState) {
    let Some(p) = ui
        .input(|i| i.pointer.hover_pos())
        .filter(|p| rect.contains(*p))
    else {
        return;
    };
    let asked = ui.ctx().output(|o| o.cursor_icon) == egui::CursorIcon::Crosshair;
    let drawing = state.tool != Tool::Select && state.modal.is_none();
    if !(asked || drawing) {
        return;
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::None);
    let top = ui
        .ctx()
        .layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("work_cursor"),
        ))
        .with_clip_rect(rect);
    let p = Pos2::new(p.x.round() + 0.5, p.y.round() + 0.5);
    let arm = 16.0;
    let edge = Stroke::new(3.0, Color32::from_rgba_unmultiplied(15, 23, 42, 140));
    let ink = Stroke::new(1.0, Color32::from_rgb(241, 245, 249));
    for s in [edge, ink] {
        top.line_segment([p - egui::vec2(arm, 0.0), p + egui::vec2(arm, 0.0)], s);
        top.line_segment([p - egui::vec2(0.0, arm), p + egui::vec2(0.0, arm)], s);
    }
}

#[allow(clippy::too_many_arguments)]
fn show_pane(
    ui: &mut egui::Ui,
    rect: Rect,
    doc: &mut Document,
    view: ElementId,
    kind: PaneKind,
    plan: &Drawing,
    state: &mut PlanState,
    selection: &mut Selection,
    style: PaneStyle,
) -> Option<String> {
    if ui.rect_contains_pointer(rect) {
        state.in_view = Some(view);
    }
    // while a point is asked for, a click gives it and selects nothing
    let picking = state.point_pick && matches!(kind, PaneKind::Plan { .. });
    let sense = if picking {
        Sense::drag()
    } else {
        Sense::click_and_drag()
    };
    let response = ui.interact(rect, ui.id().with(("view", view)), sense);
    let painter = ui.painter_at(rect);
    if let Some(bg) = style.background {
        painter.rect_filled(rect, 0.0, bg);
    }
    // a site plan turned square to its parcel; the model stays put
    let turn = creabim_geom::turn::view_turn(doc.model(), view).to_radians();
    let unturn = |v: DVec2| DVec2::from_angle(-turn).rotate(v);

    let (mut center, mut scale) = match style.camera {
        Some(c) => c,
        None => {
            let shared = *state.cameras.entry(view).or_insert_with(|| fit(plan, rect));
            match state.area {
                // its own, starting where the first area is
                Some(a) => *state.area_cameras.entry((a, view)).or_insert(shared),
                None => shared,
            }
        }
    };
    if style.camera.is_none() && state.zoom_to_scale == Some(view) {
        state.zoom_to_scale = None;
        if let Some(ElementKind::View(v)) = doc.model().get(view).map(|e| &e.kind) {
            // a metre is 1000/scale paper mm; a screen mm is 96/25.4 points
            scale = (1000.0 / v.scale.max(1.0) * 96.0 / 25.4) as f32;
        }
    }
    let tool = match (kind, state.tool) {
        (PaneKind::Axonometric, Tool::Tag) => Tool::Tag,
        (PaneKind::Axonometric, Tool::Note) => Tool::Note,
        (PaneKind::Axonometric, Tool::Align) => Tool::Align,
        (PaneKind::Axonometric | PaneKind::Schedule, _) => Tool::Select,
        (_, t) => t,
    };
    let mm = style.mm();

    // orbit a 3D view by dragging it
    if kind == PaneKind::Axonometric && response.dragged_by(egui::PointerButton::Primary) {
        let d = response.drag_delta();
        let r = doc.edit_merged(view, "Orbit 3D view", |e| {
            if let ElementKind::View(View {
                kind: ViewKind::Axonometric { azimuth, altitude },
                ..
            }) = &mut e.kind
            {
                *azimuth = (*azimuth - d.x as f64 * 0.4).rem_euclid(360.0);
                *altitude = (*altitude + d.y as f64 * 0.4).clamp(-89.0, 89.0);
            }
        });
        if let Err(e) = r {
            return Some(e.to_string());
        }
    }

    // pan and zoom; Ctrl + middle drag zooms about where it started (MU39)
    let ctrl_mid =
        response.dragged_by(egui::PointerButton::Middle) && ui.input(|i| i.modifiers.command);
    if ctrl_mid {
        let k = (1.0 - response.drag_delta().y * 0.01).clamp(0.5, 2.0);
        if let Some(at) = ui.input(|i| i.pointer.press_origin()) {
            let xf = Xf {
                rect,
                center,
                scale,
                turn,
            };
            let before = xf.to_world(at);
            scale = (scale * k).clamp(2.0, 2000.0);
            let xf = Xf {
                rect,
                center,
                scale,
                turn,
            };
            center += before - xf.to_world(at);
        }
    } else if response.dragged_by(egui::PointerButton::Secondary)
        || response.dragged_by(egui::PointerButton::Middle)
    {
        let d = response.drag_delta() / scale;
        center -= unturn(DVec2::new(d.x as f64, -d.y as f64));
    }
    if response.hovered() {
        // a touchpad's two fingers pan; a wheel and a pinch zoom (MU24)
        let (pan, scroll) = wheel(ui);
        center -= unturn(DVec2::new(pan.x as f64, -pan.y as f64)) / scale as f64;
        if scroll != 0.0 {
            if let Some(hover) = response.hover_pos() {
                let xf = Xf {
                    rect,
                    center,
                    scale,
                    turn,
                };
                let before = xf.to_world(hover);
                scale = (scale * (1.0 + scroll * 0.002)).clamp(2.0, 2000.0);
                let xf = Xf {
                    rect,
                    center,
                    scale,
                    turn,
                };
                center += before - xf.to_world(hover);
            }
        }
    }
    // zoom and pan buttons, for a mouse without a wheel button or a
    // trackpad (MU18): zoom in, zoom out, fit, and a hand dragged to pan
    if style.decorations && style.camera.is_none() {
        // the selection, framed as the drawing is (MU24)
        let picked = creabim_geom::PlanView {
            items: plan
                .items
                .iter()
                .filter(|i| selection.contains(i.id()))
                .cloned()
                .collect(),
        };
        let fit_sel = (!picked.items.is_empty()).then(|| fit(&picked, rect));
        // asked from the take-off: frame what it picked, once
        if state.frame_selection_in == Some(view) {
            state.frame_selection_in = None;
            if let Some((c, k)) = fit_sel {
                center = c;
                // not closer than a room's width across the pane
                scale = k.min(rect.width().min(rect.height()) / 4.0);
            }
        }
        if let Some((c, k)) = nav_column(ui, rect, view, || fit(plan, rect), fit_sel, center, scale)
        {
            center = c;
            scale = k;
        }
    }
    if style.camera.is_none() {
        match state.area {
            Some(a) => {
                state.area_cameras.insert((a, view), (center, scale));
            }
            None => {
                state.cameras.insert(view, (center, scale));
            }
        }
    }
    let xf = Xf {
        rect,
        center,
        scale,
        turn,
    };

    if style.decorations && kind != PaneKind::Schedule {
        let (grid, axes) = plan_look();
        if grid {
            draw_metric_grid(&painter, &xf);
        }
        // the origin in a plan, faint: where the building is anchored, red
        // along X and green along Y as in 3D (MU40)
        if axes && matches!(kind, PaneKind::Plan { .. }) {
            draw_origin_axes(&painter, &xf);
        }
    }
    // a point asked for: a cross follows the pointer, a click gives it
    if picking {
        if let Some(h) = response.hover_pos() {
            let w = xf.to_world(h);
            let step = crate::snaps::current_step();
            // the drawing tools' snaps (MU39): corners, middles, where
            // guides and lines cross, along a guide; else the grid step
            let cfg = state.snap.live(ui.input(|i| i.modifiers.alt));
            let from = state.point_from.map(|f| f.extend(0.0));
            let snapped = state.snaps.get(&view).and_then(|(_, _, sn)| {
                sn.snap(
                    &cfg,
                    h,
                    &|p: DVec3| Some(xf.to_screen(p.truncate())),
                    from,
                    Some(w.extend(0.0)),
                )
            });
            if let Some(sn) = snapped {
                let top = ui
                    .ctx()
                    .layer_painter(egui::LayerId::new(
                        egui::Order::Foreground,
                        ui.id().with("picksnap"),
                    ))
                    .with_clip_rect(rect);
                crate::snaps::draw(
                    &top,
                    sn,
                    xf.to_screen(sn.p.truncate()),
                    from.map(|f| xf.to_screen(f.truncate())),
                );
            }
            let corner = snapped
                .filter(|s| s.kind.is_point())
                .map(|s| s.p.truncate());
            let along = snapped
                .filter(|s| !s.kind.is_point())
                .map(|s| s.p.truncate());
            let w = match corner.or(if state.point_lines { None } else { along }) {
                Some(c) => c,
                None if step > 0.0 => (w / step).round() * step,
                None => w,
            };
            state.point_hover = Some(w);
            // a straight line of the drawing under the pointer: a guide, a
            // wall's face, an edge
            let line = if state.point_lines && corner.is_none() {
                let reach = 6.0 / scale as f64;
                let to_seg = |a: DVec2, b: DVec2| {
                    let ab = b - a;
                    let t = ((w - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
                    (a + ab * t).distance(w)
                };
                plan.items
                    .iter()
                    .flat_map(|it| match it {
                        PlanItem::Line { a, b, .. } => vec![(*a, *b)],
                        PlanItem::Polygon { points, .. } => (0..points.len())
                            .map(|i| (points[i], points[(i + 1) % points.len()]))
                            .collect(),
                        _ => vec![],
                    })
                    .filter(|(a, b)| a.distance(*b) > 1e-6 && to_seg(*a, *b) < reach)
                    .min_by(|p, q| to_seg(p.0, p.1).total_cmp(&to_seg(q.0, q.1)))
            } else {
                None
            };
            if let Some((a, b)) = line {
                let top = ui
                    .ctx()
                    .layer_painter(egui::LayerId::new(
                        egui::Order::Foreground,
                        ui.id().with("pickline"),
                    ))
                    .with_clip_rect(rect);
                top.line_segment(
                    [xf.to_screen(a), xf.to_screen(b)],
                    Stroke::new(3.0, SPLIT_RED),
                );
            }
            let c = xf.to_screen(w);
            let top = ui
                .ctx()
                .layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    ui.id().with("pick"),
                ))
                .with_clip_rect(rect);
            let s = Stroke::new(1.5, accent_selected());
            top.line_segment([c - egui::vec2(12.0, 0.0), c + egui::vec2(12.0, 0.0)], s);
            top.line_segment([c - egui::vec2(0.0, 12.0), c + egui::vec2(0.0, 12.0)], s);
            top.circle_stroke(c, 5.0, s);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            if ui.input(|i| i.pointer.primary_clicked()) {
                match line {
                    Some(l) => state.point_line_picked = Some(l),
                    None => state.point_picked = Some(w),
                }
                if !state.point_lines {
                    state.point_pick = false;
                }
            }
        }
        if ui.input(|i| i.pointer.secondary_clicked() || i.key_pressed(egui::Key::Escape)) {
            state.point_pick = false;
        }
    }
    // the references shown in this view, under the drawing (MU19); first
    // those of the plan traced under it (the site plan's cadastre)
    if style.decorations {
        if let Some(under) = underlay_view(doc.model(), view) {
            for over in [false, true] {
                crate::trace::draw_view(
                    &painter,
                    doc.model(),
                    &mut state.ref_cache,
                    under,
                    over,
                    &|p| xf.to_screen(p),
                );
            }
        }
        crate::trace::draw_view(
            &painter,
            doc.model(),
            &mut state.ref_cache,
            view,
            false,
            &|p| xf.to_screen(p),
        );
    }
    // the slabs of a plan's level: a light fill under the rest, stronger
    // where the pointer is, so they can be seen and clicked
    let slabs = match kind {
        PaneKind::Plan { level } => level_slabs(doc.model(), level, plan),
        _ => vec![],
    };
    // pre-selection: what a click here would take, and what else is
    // under the pointer (Tab cycles them)
    let pane = Pane::View(view);
    if !response.dragged() {
        // (the Align tool takes faces in a 3D view, so Tab reaches them)
        let reading = (matches!(tool, Tool::Select | Tool::Tag)
            || (tool == Tool::Align && kind == PaneKind::Axonometric))
            && state.modal.is_none()
            && state.boxsel.is_none()
            // in Edit mode Tab is Layers', in a drag the typed length's
            && state.edit.is_none()
            && state.grip.is_none();
        let pointer = response.hover_pos().filter(|_| reading);
        let tol = 6.0 / xf.scale as f64;
        let rev = doc.model().revision();
        let mut hover = state.hover.take();
        let said = hoverpick::track(ui.ctx(), &mut hover, pane, pointer, rev, doc.model(), |p| {
            under_pointer(state, doc, view, kind, plan, xf.to_world(p), tol, mm)
        });
        state.hover = hover;
        if said.is_some() {
            state.status = said;
        }
    }
    // Alt+click on an element picks up its parameters: its tool is taken
    // up, set as it is, and draws the next one the same (George
    // 2026-11-20, as ArchiCAD's). Not while a tool is part way through,
    // where Alt places a point free of snaps.
    let alt_click = response.clicked()
        && ui.input(|i| i.modifiers.alt && !i.modifiers.command)
        && !state.has_input()
        && state.modal.is_none()
        && state.grip.is_none();
    if alt_click {
        if let Some(p) = response.interact_pointer_pos() {
            let tol = 6.0 / xf.scale as f64;
            let mut under = under_pointer(state, doc, view, kind, plan, xf.to_world(p), tol, mm);
            if let Some(h) = state.hover.as_ref().and_then(|h| h.at(pane, p)) {
                under.retain(|id| *id != h);
                under.insert(0, h);
            }
            let sel = selection.all();
            if let Some(id) = crate::pickup::choose(&under, &sel) {
                state.status = Some(match crate::pickup::pick_up(state, doc.model(), id) {
                    Ok(msg) | Err(msg) => msg,
                });
                return None;
            }
        }
    }
    let hovered = hoverpick::highlighted(&state.hover)
        .filter(|id| !selection.contains(*id) && !response.dragged());
    let hovered_slab = hovered.filter(|id| slabs.iter().any(|(s, _)| s == id));
    // only the slab under the pointer or selected is filled: a faint fill
    // on every slab showed only on those whose outline the plan draws
    // (a kitchen's tiled floor beside a room separator), and read as a
    // colour of that floor (George 2026-11-24)
    for (id, points) in &slabs {
        let fill = if selection.contains(*id) {
            SLAB_SELECTED
        } else if hovered_slab == Some(*id) {
            SLAB_HOVER
        } else {
            continue;
        };
        fill_polygon(&painter, &xf, points, fill);
    }
    let xray = state.xray.contains(&view);
    // a type's instances shown in the model: drawn as selected, the rest
    // faint when asked
    let ghost = state.spotlight_ghost && !state.spotlight.is_empty();
    let mut faint = painter.clone();
    faint.set_opacity(0.22);
    // the view's graphic overrides, as on its sheets (MU27)
    let overrides = view_overrides(doc.model(), view);
    for item in &plan.items {
        let lit = state.spotlight.contains(&item.id());
        let selected = selection.contains(item.id()) || lit;
        if ghost && !selected {
            draw_item(&faint, &xf, item, false, mm);
        } else if xray {
            draw_item_xray(&painter, &xf, item, selected, mm, doc.model());
        } else if !selected && state.failing.contains(&item.id()) {
            let o = Ovr {
                colour: Some(Color32::from_rgb(220, 40, 40)),
                proj: 1.6,
                cut: 1.4,
                ..overrides.get(&item.id()).copied().unwrap_or_default()
            };
            draw_item_with(&painter, &xf, item, false, mm, &o);
        } else if let Some(o) = overrides.get(&item.id()) {
            let mut p = painter.clone();
            if o.fade > 0.0 && !selected {
                p.set_opacity(1.0 - o.fade);
            }
            draw_item_with(&p, &xf, item, selected, mm, o);
        } else {
            draw_item(&painter, &xf, item, selected, mm);
        }
    }
    // a fixture's connector under the pointer says what it is: ZTI-SV
    // studená voda, DN 20, at its height (George 2026-11-23)
    if let (PaneKind::Plan { .. }, Some(h)) = (kind, response.hover_pos()) {
        let at = xf.to_world(h);
        let reach = creabim_geom::objects::CONNECTOR_MARK.max(5.0 / xf.scale as f64);
        let model = doc.model();
        let found = plan.items.iter().find_map(|it| match it {
            PlanItem::Arc {
                id, center, radius, ..
            } if (*radius - creabim_geom::objects::CONNECTOR_MARK).abs() < 1e-9
                && center.distance(at) <= reach =>
            {
                let e = model.get(*id)?;
                creabim_core::fixture::connectors(model, e)
                    .into_iter()
                    .find(|c| c.at.truncate().distance(*center) < 1e-6)
            }
            _ => None,
        });
        if let Some(c) = found {
            let text = format!(
                "{} {}, DN {:.0}, {} {} m",
                c.kind.label(),
                crate::i18n::tr(c.kind.name()),
                c.dn,
                crate::i18n::tr("height"),
                crate::i18n::num(c.at.z, 3)
            );
            let font = egui::FontId::proportional(13.0);
            let vis = ui.visuals();
            let (ink, ground) = (vis.text_color(), vis.window_fill);
            let galley = painter.layout_no_wrap(text, font, ink);
            let pos = h + egui::vec2(14.0, -24.0);
            let rect = egui::Rect::from_min_size(pos, galley.size()).expand(5.0);
            painter.rect_filled(rect, 4.0, ground);
            painter.rect_stroke(
                rect,
                4.0,
                Stroke::new(1.0, crate::theme::interaction()),
                egui::StrokeKind::Outside,
            );
            painter.galley(pos, galley, ink);
        }
    }
    // a selected window or door of a plan shows its fire-dangerous space,
    // unless the plan shows every opening's already
    if let PaneKind::Plan { level } = kind {
        let shown = matches!(
            doc.model().get(view).map(|e| &e.kind),
            Some(ElementKind::View(v)) if v.fire_distances
        );
        if !shown {
            let openings: Vec<ElementId> = selection
                .active
                .iter()
                .chain(&selection.others)
                .copied()
                .filter(|id| {
                    matches!(
                        doc.model().get(*id).map(|e| &e.kind),
                        Some(ElementKind::Opening(_))
                    )
                })
                .collect();
            if !openings.is_empty() {
                let workers = state.workers.clone();
                for item in selected_pnps(workers.as_ref(), doc.model(), level, &openings, mm) {
                    draw_item(&painter, &xf, &item, false, mm);
                }
            }
        }
    }
    // the references drawn over the model, then the outline of each one
    // selected or hovered, which is where it is picked (MU19)
    if style.decorations {
        crate::trace::draw_view(
            &painter,
            doc.model(),
            &mut state.ref_cache,
            view,
            true,
            &|p| xf.to_screen(p),
        );
        for (id, r) in creabim_core::reference::in_view(doc.model(), view) {
            let lit = selection.contains(id);
            if !(lit || hovered == Some(id)) {
                continue;
            }
            if let Some(c) = r.outline() {
                let mut pts: Vec<Pos2> = c.iter().map(|p| xf.to_screen(*p)).collect();
                pts.push(pts[0]);
                let ink = if lit {
                    accent_selected()
                } else {
                    accent_selected().gamma_multiply(0.6)
                };
                painter.extend(egui::Shape::dashed_line(
                    &pts,
                    Stroke::new(1.5, ink),
                    6.0,
                    4.0,
                ));
            }
        }
    }
    // a dimension that holds its spacing shows a small closed padlock by
    // its value, on screen only: paper prints it as any dimension. Left
    // alone it is a faint ghost; selected, or with an end selected, it
    // shows strongly
    for item in &plan.items {
        if let PlanItem::Dimension {
            id,
            a,
            b,
            offset,
            witness,
            text,
            look,
            place,
            ..
        } = item
        {
            let current = match doc.model().get(*id).map(|e| &e.kind) {
                Some(ElementKind::Dimension(d)) if d.held.is_some() => Some(
                    selection.contains(*id)
                        || [d.a.host, d.b.host]
                            .into_iter()
                            .flatten()
                            .any(|h| selection.contains(h)),
                ),
                _ => None,
            };
            if let Some(current) = current {
                let g = dimension_geometry(*a, *b, *offset, *witness, look, mm).placed(place, mm);
                let px = crate::annotate::text_px(look, mm, &xf);
                let half = paper::text_width(text, look.size) * mm * xf.scale as f64 / 2.0;
                let along = DVec2::from_angle(g.angle);
                let at = xf.to_screen(g.text_at);
                let dir = Vec2::new(along.x as f32, -along.y as f32);
                let spot = at + dir * (half as f32 + px * 0.9);
                crate::tempdims::held_mark(&painter, spot, px.clamp(9.0, 16.0), current);
            }
        }
    }
    // footings: an ordinary plan doesn't show them, but while the Footing
    // tool is on it shows its level's, and a selected one always shows
    // (A3-1)
    if let PaneKind::Plan { level } = kind {
        draw_footings(
            &painter,
            &xf,
            doc.model(),
            level,
            tool == Tool::Footing,
            selection,
        );
    }
    // 3D crop boxes in plans and sections (A4-5): the selected one, and
    // every one whose frame is shown, dashed in the crop colour
    if style.decorations {
        for (id, lo, hi) in crop_rects(doc.model(), view) {
            let selected = selection.contains(id);
            let shown = matches!(
                doc.model().get(id).map(|e| &e.kind),
                Some(ElementKind::CropBox(c)) if !c.frame_hidden
            );
            if !(selected || shown) {
                continue;
            }
            let c = Color32::from_rgb(217, 115, 64);
            let w = if selected { 1.8 } else { 1.0 };
            let corners = [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y), lo];
            let pts: Vec<Pos2> = corners.iter().map(|p| xf.to_screen(*p)).collect();
            for seg in pts.windows(2) {
                painter.extend(egui::Shape::dashed_line(seg, Stroke::new(w, c), 6.0, 4.0));
            }
        }
    }
    // a selected mark is traced in the accent, as a hover traces it
    for item in plan.items.iter().filter(|it| is_mark(it)) {
        if selection.contains(item.id()) && !ghost {
            trace(&painter, &xf, item, accent_selected(), mm);
        }
    }
    if let Some(id) = hovered {
        draw_hover(&painter, &xf, &plan.items, id, mm);
    }
    if let Some(id) = hoverpick::badge(ui.ctx(), &mut state.hover, pane, doc.model()) {
        if ui.input(|i| i.modifiers.shift) {
            selection.toggle(id);
        } else {
            selection.set(Some(id));
        }
        state.status = Some(format!(
            "{} selected.",
            hoverpick::describe(doc.model(), id)
        ));
    }
    if let Some((_, points)) = slabs.iter().find(|(id, _)| Some(*id) == hovered_slab) {
        // its edge over the walls that sit on it
        let pts: Vec<Pos2> = points.iter().map(|p| xf.to_screen(*p)).collect();
        painter.add(egui::Shape::closed_line(pts, Stroke::new(2.0, SLAB_EDGE)));
    }
    crate::annotate::draw_grips(&painter, &xf, doc.model(), &plan.items, selection, mm);
    if tool == Tool::Select {
        // the far ends of the selected dimensions' witness lines
        for (_, _, ends) in selected_witness_ends(doc.model(), view, selection) {
            for e in ends {
                painter.rect(
                    egui::Rect::from_center_size(xf.to_screen(e.start), egui::Vec2::splat(6.0)),
                    0.0,
                    Color32::WHITE,
                    Stroke::new(1.5, crate::theme::interaction()),
                    egui::StrokeKind::Middle,
                );
            }
        }
    }
    // a selected roof's edges numbered, as its Slopes by edge list them
    if matches!(kind, PaneKind::Plan { .. }) {
        if let Some(creabim_core::Element {
            kind: creabim_core::ElementKind::Roof(r),
            ..
        }) = selection.active.and_then(|id| doc.model().get(id))
        {
            let n = r.boundary.len();
            let ccw = creabim_core::polygon::signed_area2(&r.boundary) > 0.0;
            for i in 0..n {
                let (a, b) = (r.boundary[i], r.boundary[(i + 1) % n]);
                let d = (b - a).normalize_or_zero();
                let out = if ccw { -d.perp() } else { d.perp() };
                let mid = xf.to_screen((a + b) / 2.0);
                let away = (xf.to_screen((a + b) / 2.0 + out) - mid).normalized();
                let at = mid + away * 12.0;
                let text = format!("{}", i + 1);
                painter.circle(
                    at,
                    8.0,
                    Color32::WHITE,
                    Stroke::new(1.0, crate::theme::interaction()),
                );
                painter.text(
                    at,
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional(10.0),
                    crate::theme::interaction(),
                );
            }
        }
    }
    // a selected door's or window's flip arrows beside it, as Revit's
    if matches!(kind, PaneKind::Plan { .. }) && tool == Tool::Select {
        if let Some(msg) = flip_arrows(ui, &painter, &xf, doc, selection) {
            state.status = Some(msg);
        }
    }
    crate::sketch::draw_marks_in_pane(&painter, doc.model(), selection.active, kind, &xf);
    // the centre lines the Align tool can take here
    let centre_lines = match (tool, kind) {
        (Tool::Align, PaneKind::Plan { .. } | PaneKind::Section { .. }) => {
            pane_centre_lines(state, doc, view, kind, plan)
        }
        _ => Arc::new(vec![]),
    };
    if tool == Tool::Align && kind != PaneKind::Axonometric {
        let model = doc.model();
        let hover = response.hover_pos().and_then(|p| {
            crate::aligntool::hover_edge(
                model,
                &state.align,
                &plan.items,
                &centre_lines,
                xf.to_world(p),
                6.0 / xf.scale as f64,
            )
        });
        crate::aligntool::draw_picks(&painter, &xf, &state.align, view, hover, &centre_lines);
    }
    if tool == Tool::Trim && matches!(kind, PaneKind::Plan { .. }) {
        crate::trimtool::draw(&painter, &xf, doc.model(), &state.trim);
    }

    let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
    // holding Alt picks free of snaps
    let snap_cfg = state.snap.live(alt);
    // the Align tool in a 3D view works on the model's faces
    let align_under = match (kind, tool) {
        (PaneKind::Axonometric, Tool::Align) => {
            let fs = axo_frame_snaps(state, doc, view);
            let under = match (&fs, response.hover_pos()) {
                (Some(fs), Some(p)) => axo_align_under(state, doc, view, fs, &xf, p, &snap_cfg),
                _ => Default::default(),
            };
            if let Some(fs) = &fs {
                let project = |m: DVec3| Some(xf.to_screen(fs.0.project(m).truncate()));
                crate::align3d::draw(&painter, &project, doc.model(), &state.align, &under);
            }
            Some(under)
        }
        _ => None,
    };
    // snaps: the selection and what joins it are left out while selecting,
    // since dragging them must not snap to themselves
    let moving = state
        .modal
        .as_ref()
        .filter(|m| m.pane == Some(view))
        .and_then(|m| m.snap_exclude(doc));
    // an underlay's own points and lines snap while points are picked on
    // it (Scale by two points, Align, Clip), though it is selected; where
    // it goes (the stretch's end, Align's model line) is not on it
    // (George, 2026-12-02)
    let on_ref = state.calibrate.is_some()
        || state.clip_ref.is_some()
        || state.align_ref.as_ref().is_some_and(|(_, p)| p.len() < 2);
    let onto_ref = match (&state.stretch, &state.align_ref) {
        (Some(st), _) => Some(st.id),
        (None, Some((id, p))) if p.len() >= 2 => Some(*id),
        _ => None,
    };
    let exclude = match (moving, tool) {
        (Some(ids), _) => ids,
        // the building is picked by its column's centre, selected or not
        _ if state.place_point.is_some() => vec![],
        _ if on_ref => vec![],
        _ if onto_ref.is_some() => onto_ref.into_iter().collect(),
        (None, Tool::Select) => selection
            .active
            .map(|id| joined_with(doc, id))
            .unwrap_or_default(),
        _ => vec![],
    };
    if matches!(kind, PaneKind::Plan { .. } | PaneKind::Section { .. }) {
        // only where the pointer works: a drawing beside the one drawn in
        // gets its snaps when the pointer comes to it
        let works = ui.rect_contains_pointer(rect)
            || response.hovered()
            || response.dragged()
            || response.clicked()
            || state.grip.is_some()
            || state.modal.as_ref().is_some_and(|m| m.pane == Some(view));
        if works {
            refresh_snaps(state, doc.model(), view, plan, &exclude);
        } else {
            state
                .snaps
                .entry(view)
                .or_insert_with(|| (0, vec![], Snapper::new()));
        }
        // the drawings' lines near the pointer, to snap to
        if let (Some(h), Some((_, _, s))) = (response.hover_pos(), state.snaps.get_mut(&view)) {
            s.focus(
                xf.to_world(h),
                snaps::TOLERANCE as f64 / (xf.scale as f64).max(1e-9),
            );
        }
    }
    let pane_project = |p: DVec3| Some(xf.to_screen(p.truncate()));
    // a line starts from the tool's first click, or the sketch's last corner
    let sketch_last = state
        .sketch
        .as_ref()
        .filter(|d| d.pane == Some(view))
        .and_then(|d| Some(d.plane.to_model(*d.points.last()?)));
    let from_pane = |m: DVec3| match kind {
        PaneKind::Section { start, end } => model_to_pane(Space::Section { start, end }, m),
        _ => m.truncate(),
    };
    let last = state
        .outline
        .as_ref()
        .and_then(|o| o.points.last().copied());
    // the Line, Polyline and Detail tools' path goes on from its last point
    let detail_last = crate::detailtool::last_point(state, view);
    let drawing_from = state
        .pending
        .or(sketch_last.map(from_pane))
        .or(last)
        .or(detail_last)
        .map(|a| a.extend(0.0));
    // temporary guide lines: from the points and edges rested on in the
    // drawing tools, and through where the line being drawn starts
    let guided = matches!(kind, PaneKind::Plan { .. } | PaneKind::Section { .. })
        && tool != Tool::Select
        && snap_cfg.allows(SnapKind::OnTempGuide);
    let guide_from = drawing_from.or(state.dim.first().map(|d| d.1.extend(0.0)));
    let guides = if guided {
        let refs = state.refs.get(&view).map_or(&[][..], |r| r.as_slice());
        let _p = crate::app::Perf::new("plan snaps: guides");
        let mut g = snaps::temp_guides(refs, guide_from, state.guide_angle());
        // parallel to the edges run over lately, through the start point
        if state.par_edges.0 == Some(view) {
            snaps::parallel_guides(&mut g, &state.par_edges.1, guide_from);
        }
        g
    } else {
        vec![]
    };
    // the points of the shape being drawn here, for the next to line up with
    let track = {
        let shape = shape_points(state, view, kind, &from_pane);
        // (with guide lines on, points rested on make guides instead)
        let rested: Vec<DVec3> = match (&state.rested, drawing_from) {
            ((Some(v), pts), Some(_)) if *v == view && !guided => {
                pts.iter().map(|p| p.extend(0.0)).collect()
            }
            _ => vec![],
        };
        let shape: Vec<DVec3> = shape.iter().map(|p| p.extend(0.0)).collect();
        snaps::track_points(&shape, &rested)
    };
    // a host tool's host under the pointer wins over snaps and guides
    // before the first click; Tab goes through overlapping hosts (A3-2)
    let host_hits: Vec<ElementId> = match (kind, response.hover_pos()) {
        (PaneKind::Plan { level }, Some(p)) if crate::memberstool::hosted(tool) => {
            let _p = crate::app::Perf::new("plan snaps: hosts");
            crate::memberstool::hosts_at(doc.model(), level, tool, state, xf.to_world(p))
        }
        _ => vec![],
    };
    let host = (!host_hits.is_empty()).then(|| host_hits[state.host_cycle % host_hits.len()]);
    if response.hovered() {
        state.host_pick = host;
        if host_hits.len() < 2 {
            state.host_cycle = 0;
        }
        state.draw_dims.host_many = host_hits.len() >= 2;
    }
    let guides = if host.is_some() { vec![] } else { guides };
    let tracked = response
        .hover_pos()
        .filter(|_| host.is_none())
        .and_then(|p| {
            let _p = crate::app::Perf::new("plan snaps: guided");
            let snapper = &state.snaps.get(&view)?.2;
            snapper.snap_guided(
                &snap_cfg,
                p,
                &pane_project,
                drawing_from,
                &track,
                &guides,
                Some(xf.to_world(p).extend(0.0)),
            )
        });
    let tool_snap = tracked.as_ref().map(|t| t.snap);
    let tool_align = tracked.as_ref().and_then(|t| t.align);
    let now = ui.input(|i| i.time);
    if guided {
        // rest on a point or edge (or press Q over it) to pick it as a
        // reference, and again to drop it
        let under = response.hover_pos().and_then(|p| {
            let snapper = &state.snaps.get(&view)?.2;
            let s = snapper.snap(&snap_cfg, p, &pane_project, None, None)?;
            snapper.reference_at(&s)
        });
        let q = response.hovered()
            && !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Q) && !i.modifiers.command);
        click_is_not_a_rest(state, tool, response.clicked(), under, now);
        // an edge run over while drawing is taken at once, for a line
        // parallel to it (George 2026-12-18: "pomocná čiara rovnobežky")
        // (a new line or shape starts with none)
        match (guide_from, under.filter(|_| host.is_none())) {
            (None, _) => state.par_edges.1.clear(),
            (Some(_), Some(snaps::Reference::Edge { a, b, arc: None })) => {
                take_parallel(state, view, a.truncate(), b.truncate())
            }
            _ => {}
        }
        let under = under.filter(|_| host.is_none());
        if let Some(msg) = rest_reference(state, view, under, now, q) {
            state.status = Some(msg);
        }
        // the app draws no frames while nothing moves (A6), so a pointer
        // resting still would never be seen to rest: ask for one frame
        // just after the dwell (MU21, guide lines stopped appearing)
        if matches!(state.ref_rest, Some((_, _, false))) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(REST_DWELL + 0.05));
        }
        // guide lines last while they are used: a snap following one, or
        // a shape being drawn from them; otherwise they go after a while
        let following = tracked.as_ref().is_some_and(|t| !t.guides.is_empty());
        fade_references(state, view, now, following || drawing_from.is_some());
        if state.refs.get(&view).is_some_and(|r| !r.is_empty()) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(REF_FADE / 4.0));
        }
    } else {
        // a point snapped to and rested on while drawing is tracked too
        rest_on(state, view, tool_snap, drawing_from.is_some(), now);
        // a frame after the dwell, as nothing repaints while the pointer
        // rests (A6, MU21)
        if state.rest.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(450));
        }
    }
    if guided {
        // the references, and their guides faintly; those a snap follows
        // are drawn again with it
        if let Some(refs) = state.refs.get(&view).filter(|_| host.is_none()) {
            snaps::draw_references(&painter, &pane_project, refs);
        }
        snaps::draw_guides(&painter, &pane_project, &guides, &[]);
        if response.hovered() {
            let on = tracked.as_ref().and_then(|t| t.guides.first().copied());
            state.hover_guide = on.and_then(|i| guides.get(i)).map(|g| (view, *g));
        }
        // K keeps the guide line under the pointer
        if response.hovered()
            && !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::K) && !i.modifiers.command)
        {
            let g = state.hover_guide.filter(|h| h.0 == view).map(|h| h.1);
            state.status = Some(match keep_guide(doc, kind, g) {
                Ok(msg) => msg,
                Err(e) => format!("Couldn't do that: {e}"),
            });
        }
    }
    let pointer_world = response.hover_pos().map(|p| match kind {
        PaneKind::Plan { .. } | PaneKind::Section { .. } if !shift => {
            tool_snap.map_or(xf.to_world(p), |s| s.p.truncate())
        }
        PaneKind::Plan { level } => snap(
            doc,
            level,
            &xf,
            xf.to_world(p),
            state.pending.or(detail_last),
            shift,
            &[],
            &snap_cfg,
        ),
        PaneKind::Axonometric | PaneKind::Schedule => xf.to_world(p),
        PaneKind::Section { .. } => {
            let mut p = xf.to_world(p);
            if let (true, Some(a)) = (shift, state.pending.or(detail_last)) {
                let d = p - a;
                p = if d.x.abs() >= d.y.abs() {
                    DVec2::new(p.x, a.y)
                } else {
                    DVec2::new(a.x, p.y)
                };
            }
            if snap_cfg.allows(SnapKind::Grid) && snap_cfg.step_len() > 0.0 {
                let s = snap_cfg.step_len();
                (p / s).round() * s
            } else {
                p
            }
        }
    });

    // the tracker: a typed length and angle take over from the pointer
    // while a line is being drawn, and Enter places it (2.10)
    let line_tool = matches!(
        tool,
        Tool::Wall
            | Tool::Section
            | Tool::Elevation
            | Tool::Grid
            | Tool::Beam
            | Tool::Pipe
            | Tool::Railing
            | Tool::RetainingWall
            | Tool::Fence
            | Tool::Footing
            | Tool::Gutter
            | Tool::Soffit
            | Tool::RoomSeparator
            | Tool::Tiling
    ) && matches!(kind, PaneKind::Plan { .. })
        || matches!(tool, Tool::Line | Tool::Polyline)
            && matches!(kind, PaneKind::Plan { .. } | PaneKind::Section { .. });
    let mut tracker_enter = false;
    // what is being set: a line's length and angle, a rectangle's sides, a
    // radius... An outline drawn here takes them too (George 2026-12-22)
    let outline_here = matches!(kind, PaneKind::Plan { level }
        if state.outline.as_ref().is_some_and(|o| o.level == level));
    let whole_shape =
        matches!(kind, PaneKind::Plan { .. }) && tool.draws_outline() && state.pending.is_some();
    let aim = (line_tool || outline_here || whole_shape)
        .then(|| crate::drawways::Aim::of(state, state.pending.or(detail_last)))
        .flatten();
    let hover_world = match (aim, pointer_world) {
        (Some(aim), Some(b)) if response.hovered() => {
            if state.tracker.keys(ui.ctx()) == crate::tracker::Keys::Enter {
                tracker_enter = true;
            }
            Some(aim.point(&state.tracker, b))
        }
        _ => {
            if state.pending.is_none()
                && state.outline.is_none()
                && !state.tracker.fields.iter().all(String::is_empty)
            {
                state.tracker.clear();
            }
            pointer_world
        }
    };
    if let Some(p) = hover_world {
        // an arc about a centre goes the way the pointer went round it
        state.ways.track(state.pending, p);
        if let Some(o) = state.outline.as_mut().filter(|_| outline_here) {
            o.track(state.ways.side, p);
        }
    }
    // temporary dimensions while drawing: from the point being placed (or
    // what a click would place) to the construction beside it, and a
    // typed value setting one of them (George 2026-12-07, as Revit's)
    let (draw_dims, draw_enter, hover_world) = draw_dims_here(
        ui,
        doc,
        kind,
        tool,
        view,
        hover_world,
        detail_last,
        &response,
        state,
    );

    // the Slab tool's modes, and Line / Arc while clicking a slab outline
    if let PaneKind::Plan { level } = kind {
        let slab_outline = state
            .outline
            .as_ref()
            .is_some_and(|o| o.level == level && !o.is_wall());
        if tool.draws_outline() || slab_outline {
            let modes = tool.draws_outline();
            if let Some(msg) =
                crate::slabtool::controls(ui, rect, Some(view), modes, doc, state, selection)
            {
                state.status = Some(msg);
            }
        }
    }

    // drawing a slab, or redrawing a slab or wall, on this plan's level
    if let (Some(o), PaneKind::Plan { level }) = (&state.outline, kind) {
        if o.level == level {
            let o = o.clone();
            let project = |p: DVec3| Some(xf.to_screen(p.truncate()));
            if let (Some(t), false) = (&tracked, shift) {
                let from = o.points.last().map(|a| xf.to_screen(*a));
                snaps::draw_guides(&painter, &project, &guides, &t.guides);
                snaps::draw_guided(&painter, &project, t, &guides, from);
            }
            o.draw(state.ways.side, &painter, &project, hover_world);
            // hard landscape and earthworks: how far the pointer is from
            // the house's load-bearing faces (George 2026-12-03)
            if let (Tool::Paving | Tool::Terrain, Some(h)) = (tool, hover_world) {
                let dims = crate::tempdims::from_house(doc.model(), level, h, state.temp_ref);
                let dark = crate::theme::Palette::of(ui.ctx()).dark;
                crate::tempdims::draw_from_house(&painter, &xf, &dims, dark);
            }
            // keys go to the pane under the pointer, as another pane may
            // show the same outline
            let here = response.hovered();
            let typing = ui.ctx().egui_wants_keyboard_input();
            let (enter, escape, backspace) = ui.input(|i| {
                (
                    here && (i.key_pressed(egui::Key::Enter)
                        || !typing && !i.modifiers.any() && i.key_pressed(egui::Key::C)),
                    here && i.key_pressed(egui::Key::Escape),
                    here && !typing && i.key_pressed(egui::Key::Backspace),
                )
            });
            if let (Some(aim), Some(b), Some(at)) = (aim, hover_world, response.hover_pos()) {
                let look = crate::handles::PillLook::of(&crate::theme::Palette::of(ui.ctx()));
                let step = snap_cfg.step_label();
                crate::tracker::draw(&painter, at, &state.tracker, &aim.fields(b), &step, &look);
            }
            // an edge asked for: the next side runs along or square to it
            if response.clicked() {
                if let Some(p) = pointer_world {
                    if crate::drawways::hold_click(doc.model(), level, p, state) {
                        return None;
                    }
                }
            }
            let click = match (
                response.clicked() || tracker_enter,
                hover_world,
                response.hover_pos(),
            ) {
                (true, Some(p), Some(h)) => {
                    let typed = state.tracker.typing();
                    state.tracker.clear();
                    Some((p, !typed && o.near_first(h, &project)))
                }
                _ => None,
            };
            let right = response.secondary_clicked() && !shift;
            let double = response.double_clicked();
            let enter = enter || std::mem::take(&mut state.close_outline);
            if click.is_some() {
                state.ways.hold = None;
            }
            let arc = state.ways.side;
            let next = state
                .outline
                .as_mut()?
                .input_more(enter, escape, right, click, arc, double, backspace);
            match next {
                Next::Drawing(hint) => state.status = Some(hint),
                Next::Cancel(msg) => {
                    state.outline = None;
                    state.status = Some(msg.into());
                }
                Next::Finish(closed) => {
                    let o = state.outline.take()?;
                    return match o.finish(doc, closed) {
                        Ok((msg, made)) => {
                            if let Some(id) = made {
                                selection.only(id);
                            }
                            state.status = Some(msg);
                            None
                        }
                        Err(e) => Some(e.to_string()),
                    };
                }
            }
            return None;
        }
    }

    // pointer edits: keyboard move, rotate and scale; sketches; grips
    let space = match kind {
        PaneKind::Plan { .. } => Some(Space::Plan),
        PaneKind::Section { start, end } => Some(Space::Section { start, end }),
        PaneKind::Axonometric | PaneKind::Schedule => None,
    };
    // temporary dimensions of the one element selected: click a value
    // and type, or click its padlock (2.10 part 3)
    // a level's in a section or elevation (A5-2)
    let level_picked = selection.active.is_some_and(|id| {
        doc.model()
            .get(id)
            .is_some_and(|e| matches!(e.kind, ElementKind::Level(_)))
            || crate::tempdims::dim_levels(doc.model(), id).is_some()
    });
    if response.clicked() {
        state.temp.click = response.interact_pointer_pos().map(|p| xf.to_world(p));
    }
    // a drafted circle selected shows its radius in any drawing
    let circle_picked = selection.others.is_empty()
        && selection
            .active
            .is_some_and(|id| !crate::tempdims::circle_dims(doc.model(), view, id).is_empty());
    let temp_level = match kind {
        PaneKind::Plan { level } if !level_picked => Some(level),
        PaneKind::Section { .. } if level_picked || circle_picked => Some(view),
        _ => None,
    };
    if let (Some(level), Tool::Select, false) = (temp_level, tool, state.temp_dims_off) {
        let quiet = state.modal.is_some()
            || state.grip.is_some()
            || state.edit.is_some()
            || state.anno_drag.is_some()
            || state.boxsel.is_some()
            || response.dragged();
        // the box the selected element's body covers, for elements
        // measured by their sides (equipment, stairs…)
        let foot = selection.active.and_then(|id| {
            let (scene, _) = cached_pick_scene(state, doc, view);
            let (lo, hi) = scene
                .iter()
                .filter(|it| it.id == id)
                .filter_map(|it| it.mesh.bounds())
                .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))?;
            Some((
                DVec2::new(lo.x as f64, lo.y as f64),
                DVec2::new(hi.x as f64, hi.y as f64),
            ))
        });
        if let Some(r) = crate::tempdims::interact(
            ui,
            doc,
            view,
            level,
            &xf,
            &painter,
            &response,
            &mut state.temp,
            selection,
            &mut state.status,
            &mut state.hint,
            quiet,
            state.temp_ref,
            foot,
        ) {
            return r;
        }
    }
    // the selected wall's angles to the walls it meets, kept while its
    // end is dragged onto another (George 2026-12-02)
    if let (PaneKind::Plan { level }, Tool::Select, false, Some(id), true, true) = (
        kind,
        tool,
        state.temp_dims_off,
        selection.active,
        selection.others.is_empty(),
        state.modal.is_none(),
    ) {
        // a click on an angle's value types a new one (George 2026-12-07)
        let live = state.grip.is_none()
            && state.edit.is_none()
            && state.anno_drag.is_none()
            && state.boxsel.is_none()
            && !response.dragged();
        if let Some(r) = crate::tempdims::wall_angles(
            ui,
            doc,
            view,
            level,
            id,
            &xf,
            &painter,
            &response,
            &mut state.temp,
            &mut state.status,
            &mut state.hint,
            live,
        ) {
            return r;
        }
    }
    if let Some(space) = space {
        let to_model = |pos: Pos2, _axis: Option<creabim_core::Axis>, pivot: DVec3| {
            Some(pane_to_model(space, xf.to_world(pos), pivot.z))
        };
        let project = |p: DVec3| Some(xf.to_screen(model_to_pane(space, p)));
        // the element another view's pointer would place, here too
        if let Some((from, g)) = &state.ghost_shared {
            if *from != state.pane_now {
                crate::ghost::draw(&painter, &project, g, accent_selected());
            }
        }
        // what the modifier being set shows: its centre, plane or cuts
        crate::modguides::draw(
            &painter,
            &state.mod_guides,
            state.mod_guides.ink.unwrap_or(accent_selected()),
            matches!(space, Space::Plan),
            &project,
        );
        // Divide's marks: ticks across in plans, lines standing in sections
        for (a, b, plan) in &state.divide_marks {
            if *plan != matches!(space, Space::Plan) {
                continue;
            }
            let (pa, pb) = (
                xf.to_screen(model_to_pane(space, *a)),
                xf.to_screen(model_to_pane(space, *b)),
            );
            if pa.distance(pb) > 1.0 {
                if state.divide_guides {
                    crate::snaps::dashed_clipped(
                        &painter,
                        &[pa, pb],
                        Stroke::new(1.5, GUIDE_COLOR),
                        8.0,
                        5.0,
                    );
                } else {
                    painter.line_segment([pa, pb], Stroke::new(2.0, accent_selected()));
                }
            }
        }
        let mut taken = vec![];
        for (at, text) in &state.divide_labels {
            let plan_label =
                (at.z - state.divide_marks.first().map_or(at.z, |m| m.0.z)).abs() < 1e-6;
            if matches!(space, Space::Plan) && !plan_label {
                continue;
            }
            divide_label(
                &painter,
                xf.to_screen(model_to_pane(space, *at)),
                text,
                accent_selected(),
                &mut taken,
            );
        }
        // the pane's snaps, lent out while a move or rotate runs here
        let lent = std::mem::take(&mut state.snaps);
        let plane_z = match kind {
            PaneKind::Plan { level } => doc.model().level(level).map_or(0.0, |l| l.elevation),
            _ => 0.0,
        };
        let snap_fn = |pos: Pos2, from: Option<DVec3>| {
            let snapper = &lent.get(&view)?.2;
            let to_pane = |p: DVec3| model_to_pane(space, p).extend(0.0);
            let pane_project = |p: DVec3| Some(xf.to_screen(p.truncate()));
            let free = Some(xf.to_world(pos).extend(0.0));
            let s = snapper.snap(&snap_cfg, pos, &pane_project, from.map(to_pane), free)?;
            let p = pane_to_model(space, s.p.truncate(), from.map_or(plane_z, |f| f.z));
            Some((p, snaps::Snap { p, ..s }))
        };
        // Move on faces: the edge under the pointer stands for the face
        // through it, square to the paper
        let pushable: std::collections::HashSet<ElementId> = if state.modal.is_some() {
            let model = doc.model();
            plan.items
                .iter()
                .map(|i| i.id())
                .filter(|id| {
                    model
                        .get(*id)
                        .is_some_and(|e| creabim_core::pushpull::can_push(&e.kind))
                })
                .collect()
        } else {
            Default::default()
        };
        // the selection's own faces win over those lying on them
        let chosen = selection.all();
        let pick_face = |pos: Pos2| {
            let takes = |id: ElementId| {
                pushable
                    .contains(&id)
                    .then_some(u8::from(chosen.contains(&id)))
            };
            let px = 1.0 / xf.scale as f64;
            crate::paneface::face_at(
                &plan.items,
                space,
                xf.to_world(pos),
                6.0 * px,
                plane_z,
                5.0 * px,
                &takes,
            )
            .map(|f| f.pick)
        };
        let map = PaneMap {
            to_model: &to_model,
            project: &project,
            look: match space {
                Space::Section { start, end } => {
                    (end - start).normalize_or_zero().perp().extend(0.0)
                }
                _ => -DVec3::Z,
            },
            snap: &snap_fn,
            pick_face: Some(&pick_face),
        };
        let hover_now = state.hover.clone();
        let pick = |p: Pos2| {
            hover_now
                .as_ref()
                .and_then(|h| h.at(pane, p))
                .or_else(|| hit_test(&plan.items, xf.to_world(p), 6.0 / xf.scale as f64, mm))
        };
        // underfloor heating zones picked, dragged and reshaped where the
        // heating is shown (George 2026-11-28)
        if let (Tool::Select, PaneKind::Plan { level }) = (tool, kind) {
            let shown = match doc.model().get(view).map(|e| &e.kind) {
                Some(ElementKind::View(v)) => {
                    creabim_core::viewmodes::DisplayMode::of(v)
                        == creabim_core::viewmodes::DisplayMode::Services
                        && v.trade
                            .is_none_or(|t| t == creabim_core::viewmodes::Trade::Heating)
                        && !v.ceiling_plan
                }
                _ => false,
            };
            if let Some(r) = crate::ufhzonedit::handle(
                doc, level, &xf, &response, &painter, state, selection, shown,
            ) {
                return r;
            }
        }
        let edits = keyboard_edits(
            ui, doc, view, space, &painter, &response, state, selection, &map, &pick,
        );
        state.snaps = lent;
        if let Some(r) = edits {
            return r;
        }
        if tool == Tool::Sketch {
            let level_z = match kind {
                PaneKind::Plan { level } => doc.model().level(level).map_or(0.0, |l| l.elevation),
                _ => 0.0,
            };
            let hover = hover_world.map(|w| pane_to_model(space, w, level_z));
            // a point snapped to something, or with increments off, is kept as is
            let exact = !snap_cfg.allows(SnapKind::Grid)
                || (!shift && tool_snap.is_some_and(|s| s.kind != SnapKind::Grid));
            if let Some(r) = sketch_tool(
                ui, doc, view, space, &xf, &painter, &response, state, selection, hover, shift,
                exact,
            ) {
                return r;
            }
        }
        if tool == Tool::Select {
            let level_z = match kind {
                PaneKind::Plan { level } => doc.model().level(level).map_or(0.0, |l| l.elevation),
                _ => 0.0,
            };
            let look = match space {
                Space::Section { start, end } => {
                    (end - start).normalize_or_zero().perp().extend(0.0)
                }
                _ => -DVec3::Z,
            };
            let snapper = &state.snaps[&view].2;
            let ray = |pos: Pos2| {
                let p = pane_to_model(space, xf.to_world(pos), level_z);
                Some(handles::Ray {
                    o: p - look * 1000.0,
                    d: look,
                })
            };
            let snap = |pos: Pos2, from: Option<DVec3>| {
                let to_pane = |p: DVec3| model_to_pane(space, p).extend(0.0);
                let pane_project = |p: DVec3| Some(xf.to_screen(p.truncate()));
                let free = Some(xf.to_world(pos).extend(0.0));
                let s = snapper.snap(&snap_cfg, pos, &pane_project, from.map(to_pane), free)?;
                let z = from.map_or(level_z, |f| f.z);
                let p = pane_to_model(space, s.p.truncate(), z);
                Some((p, snaps::Snap { p, ..s }))
            };
            // what is under others (picked with Tab, or in X-ray) can be
            // dragged by its body too
            let hover_now = state.hover.clone();
            // a fixture's mark (WC, U) or a pipe's size label is dragged
            // on its own, never its fixture or pipe with it, selected or
            // not (George 2026-11-23)
            let marks = mark_boxes(doc.model(), &plan.items, mm);
            let grab_body = |pos: Pos2, id: ElementId| {
                let w = xf.to_world(pos);
                if marks
                    .iter()
                    .any(|(lo, hi)| w.cmpge(*lo).all() && w.cmple(*hi).all())
                {
                    return None;
                }
                let on = hit_all(&plan.items, w, 6.0 / xf.scale as f64, mm).contains(&id)
                    || hover_now.as_ref().and_then(|h| h.at(pane, pos)) == Some(id);
                on.then(|| pane_to_model(space, w, level_z))
            };
            let grab_snap = |pos: Pos2, id: ElementId| {
                let only: Vec<PlanItem> = plan
                    .items
                    .iter()
                    .filter(|i| i.id() == id)
                    .cloned()
                    .collect();
                let own = Snapper::from_drawing(&only, &[]);
                let pane_project = |p: DVec3| Some(xf.to_screen(p.truncate()));
                let s = own.snap(&snap_cfg.points_only(), pos, &pane_project, None, None)?;
                Some(pane_to_model(space, s.p.truncate(), level_z))
            };
            let edge = |pos: Pos2| {
                let pane_project = |p: DVec3| Some(xf.to_screen(p.truncate()));
                let (a, b) = snapper.straight_edge(&snap_cfg, pos, &pane_project)?;
                let model = |p: DVec3| pane_to_model(space, p.truncate(), level_z);
                Some((model(a), model(b)))
            };
            let input = PaneInput {
                ray: &ray,
                project: &project,
                look,
                snap: &snap,
                grab_body: &grab_body,
                grab_snap: &grab_snap,
                body_normal: if matches!(space, Space::Section { .. }) {
                    look
                } else {
                    DVec3::Z
                },
                view: Some(view),
                face: &|_| None,
                edge: &edge,
            };
            let mut status = None;
            let edit = state.edit.is_some() && state.edit == selection.active;
            let busy = handles::interact(
                doc,
                &painter,
                &response,
                selection.active,
                None,
                edit,
                &mut state.grip,
                &mut state.grips,
                &input,
                &mut status,
            );
            if status.is_some() {
                state.status = status;
            }
            if busy {
                return None;
            }
        }
    }

    // a level line or head in a section drags the level up and down; after
    // the selection's grips, so a wall's top grip lying on a level line
    // moves the wall's top, not the level
    // the floor plans' ranges, drawn and dragged by their grips (MU34 A1)
    if let (PaneKind::Section { .. }, true) = (kind, state.plan_ranges) {
        if let Some(r) = plan_ranges(
            doc,
            &painter,
            &xf,
            &response,
            state,
            selection,
            tool == Tool::Select,
            view,
            plan,
        ) {
            return r;
        }
    }
    if let (PaneKind::Section { .. }, Tool::Select) = (kind, tool) {
        let snapped = tool_snap.filter(|s| !shift && s.kind != SnapKind::Grid);
        if let Some(r) = drag_level(doc, plan, &xf, &response, state, selection, mm, snapped) {
            return r;
        }
    }
    // a selected section line in a plan can be dragged by its ends or middle
    if let (PaneKind::Plan { .. }, Tool::Select) = (kind, tool) {
        if let Some(r) = drag_section_line(doc, &painter, &xf, &response, state, selection.active) {
            return r;
        }
    }
    // a tag, dimension or note can be dragged into place, once selected:
    // a drag that starts on one that isn't draws a box instead (MU20)
    let press_on_selected = response.drag_started_by(egui::PointerButton::Primary)
        && ui.input(|i| i.pointer.press_origin()).is_some_and(|p0| {
            hit_all(&plan.items, xf.to_world(p0), 6.0 / scale as f64, mm)
                .into_iter()
                .any(|id| selection.contains(id))
        });
    // a pipe's size label or a fixture's mark (S 16x2, WC, U) is dragged
    // straight away, selected or not: it is text only, never the pipe
    let press_on_mark = response.drag_started_by(egui::PointerButton::Primary)
        && ui.input(|i| i.pointer.press_origin()).is_some_and(|p0| {
            let w = xf.to_world(p0);
            on_mark(doc.model(), &plan.items, w, mm)
                    // a label of the water axonometry or drain sections
                    || creabim_geom::labels::movable(doc.model(), view)
                        && creabim_geom::labels::found(view, &plan.items)
                            .iter()
                            .any(|(_, _, lo, hi)| {
                                let pad = DVec2::splat(0.8);
                                w.cmpge(*lo - pad).all() && w.cmple(*hi + pad).all()
                            })
        });
    // the dot at a selected dimension's witness line end: it lies off
    // the dimension's line, so it is looked for on its own
    let press_on_witness = response.drag_started_by(egui::PointerButton::Primary)
        && ui.input(|i| i.pointer.press_origin()).is_some_and(|p0| {
            let w = xf.to_world(p0);
            let tol = 6.0 / scale as f64;
            selected_witness_ends(doc.model(), view, selection)
                .iter()
                .any(|(_, _, ends)| ends.iter().any(|e| e.start.distance(w) < tol))
        });
    let annotation_drag = state.anno.grab.is_some()
        || !response.drag_started_by(egui::PointerButton::Primary)
        || press_on_selected
        || press_on_mark
        || press_on_witness;
    // a site plan turns itself by a line, the model stays put
    let site_plan = matches!(doc.model().get(view).map(|e| &e.kind),
        Some(ElementKind::View(v)) if v.graphics.range.is_site());
    if state.north_pick && site_plan {
        state.north_pick = false;
        state.turn_pick = Some(view);
    }
    if state.place_point.is_some() && site_plan {
        return crate::placepoint::interact(
            ui,
            doc,
            plan,
            state,
            &xf,
            &painter,
            &response,
            pointer_world,
            tool_snap,
        );
    }
    if state.place_exact.is_some() && site_plan {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            state.place_exact = None;
            state.status = Some(crate::i18n::tr("The site is left as it was."));
            return None;
        }
        if response.clicked() {
            let at = xf.to_world(response.interact_pointer_pos()?);
            let tol = 12.0 / xf.scale as f64;
            let Some(line) = line_at(state, doc.model(), view, plan, at, tol) else {
                state.status = Some(crate::i18n::tr(
                    "There is no line here: click nearer a boundary, a map line or a wall.",
                ));
                return None;
            };
            let picked = state.place_exact.get_or_insert_with(Vec::new);
            picked.push(line);
            match picked.len() {
                1 => {
                    state.status = Some(crate::i18n::tr(
                        "Now click the building's side that runs along that boundary.",
                    ))
                }
                2 => {
                    state.status = Some(crate::i18n::tr(
                        "Now click the rear boundary (it may run askew).",
                    ))
                }
                _ => {
                    let lines = state.place_exact.take().unwrap_or_default();
                    // the building's outline: what the site plan cuts
                    let mut corners = vec![];
                    for it in &plan.items {
                        match it {
                            PlanItem::Line {
                                pen: Pen::Cut,
                                a,
                                b,
                                ..
                            } => corners.extend([*a, *b]),
                            PlanItem::Polygon {
                                pen: Pen::Cut,
                                points,
                                ..
                            } => corners.extend(points.iter().copied()),
                            _ => {}
                        }
                    }
                    let [d1, d2] = state.place_dist;
                    let r = match creabim_core::mapgroup::fit_exact(
                        lines[0], lines[1], lines[2], &corners, d1, d2,
                    ) {
                        Ok(r) => r,
                        Err(e) => {
                            state.status = Some(crate::i18n::tr(&e));
                            return None;
                        }
                    };
                    let tx = creabim_core::mapgroup::move_ground(doc.model(), &r);
                    if tx.ops.is_empty() {
                        state.status = Some(crate::i18n::tr(
                            "There is no map to move: download or import the site's map first.",
                        ));
                        return None;
                    }
                    if let Err(e) = doc.commit(tx) {
                        return Some(e.to_string());
                    }
                    state.status = Some(crate::i18n::tr(&format!(
                        "The site moved under the building: {d1} m from the side boundary, {d2} m from the rear one at its nearest corner. Ctrl+Z to undo."
                    )));
                }
            }
        }
        return None;
    }
    if state.place_pick.is_some() && site_plan {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            state.place_pick = None;
            state.status = Some(crate::i18n::tr("The site is left as it was."));
            return None;
        }
        if response.clicked() {
            let at = xf.to_world(response.interact_pointer_pos()?);
            let tol = 12.0 / xf.scale as f64;
            let Some((a, b)) = line_at(state, doc.model(), view, plan, at, tol) else {
                state.status = Some(crate::i18n::tr(
                    "There is no line here: click nearer a boundary, a map line or a wall.",
                ));
                return None;
            };
            // the side's corner nearer the click, and the way it runs
            let side = if a.distance(at) <= b.distance(at) {
                (a, b)
            } else {
                (b, a)
            };
            // no building drawn yet: the place's side alone turns the
            // ground square to the floor plans, the site plans staying as
            // they look (George 2026-12-11)
            let no_building = !creabim_geom::sitefoot::has_building(doc.model());
            if state.place_pick == Some(None) && no_building {
                state.place_pick = None;
                let r = creabim_core::mapgroup::square_to_plans(side.0, side.1);
                if r.degrees.abs() < 1e-9 {
                    state.status = Some(crate::i18n::tr(
                        "This side lies square to the floor plans already: draw the building along it.",
                    ));
                    return None;
                }
                let tx = creabim_core::mapgroup::turn_ground_keep_site_plans(doc.model(), &r);
                if tx.ops.is_empty() {
                    state.status = Some(crate::i18n::tr(
                        "There is no map to move: download or import the site's map first.",
                    ));
                    return None;
                }
                if let Err(e) = doc.commit(tx) {
                    return Some(e.to_string());
                }
                state.status = Some(crate::i18n::tr(
                    "The site turned square to the floor plans: this side lies level or upright in them, the site plan looks as before. Draw the building along it. Ctrl+Z to undo.",
                ));
                return None;
            }
            match state.place_pick {
                Some(None) => {
                    state.place_pick = Some(Some(side));
                    state.status = Some(crate::i18n::tr(
                        "Now click the building's matching side, near the matching corner.",
                    ));
                }
                Some(Some(ground)) => {
                    state.place_pick = None;
                    let r = creabim_core::mapgroup::fit(ground, side);
                    let tx = creabim_core::mapgroup::move_ground(doc.model(), &r);
                    if tx.ops.is_empty() {
                        state.status = Some(crate::i18n::tr(
                            "There is no map to move: download or import the site's map first.",
                        ));
                        return None;
                    }
                    if let Err(e) = doc.commit(tx) {
                        return Some(e.to_string());
                    }
                    state.status = Some(crate::i18n::tr(
                        "The site moved under the building: the corners meet, the sides run together. The S-JTSK coordinates follow the map. Ctrl+Z to undo.",
                    ));
                }
                None => {}
            }
        }
        return None;
    }
    if state.turn_pick == Some(view) {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            state.turn_pick = None;
            state.status = Some("The view is left as it was.".into());
            return None;
        }
        if response.clicked() {
            let at = xf.to_world(response.interact_pointer_pos()?);
            let tol = 12.0 / xf.scale as f64;
            let Some((a, b)) = line_at(state, doc.model(), view, plan, at, tol) else {
                state.status = Some(
                    "There is no line here: click nearer a boundary, a map line or a wall.".into(),
                );
                return None;
            };
            state.turn_pick = None;
            let now = creabim_geom::turn::view_turn(doc.model(), view);
            let turn = turn_to_line(now, a, b);
            if (turn - now).abs() < 1e-7 {
                state.status = Some("The line is level or upright already.".into());
                return None;
            }
            if let Err(e) = set_view_turn(doc, view, turn) {
                return Some(e.to_string());
            }
            state.status = Some(crate::i18n::tr(&format!(
                "View turned to {turn}°: the line lies level or upright, the model has not moved. Ctrl+Z to undo."
            )));
        }
        return None;
    }
    if state.north_pick && matches!(kind, PaneKind::Plan { .. }) {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            state.north_pick = false;
            state.status = Some("Project north is left as it was.".into());
            return None;
        }
        if response.clicked() {
            let at = xf.to_world(response.interact_pointer_pos()?);
            let tol = 12.0 / xf.scale as f64;
            let best = line_at(state, doc.model(), view, plan, at, tol);
            let Some((a, b)) = best else {
                state.status = Some(
                    "There is no line here: click nearer a boundary, a map line or a wall.".into(),
                );
                return None;
            };
            state.north_pick = false;
            // the site plans turn, each so the line lies level or upright
            // on it; the model, and so this plan, stays as drawn
            let mut tx = creabim_core::Transaction::new("Rotate project north");
            for e in doc.model().iter() {
                let ElementKind::View(v) = &e.kind else {
                    continue;
                };
                if !v.graphics.range.is_site() {
                    continue;
                }
                let mut now = e.clone();
                if let ElementKind::View(w) = &mut now.kind {
                    w.turn = turn_to_line(v.turn, a, b);
                }
                if now != *e {
                    tx = tx.replace(e.clone(), now);
                }
            }
            if tx.ops.is_empty() {
                state.status = Some("The line is level or upright already.".into());
                return None;
            }
            if let Err(e) = doc.commit(tx) {
                return Some(e.to_string());
            }
            state.status = Some(crate::i18n::tr(
                "Site plans turned: the line lies level or upright in them; the floor plans stay as drawn. Ctrl+Z to undo.",
            ));
        }
        return None;
    }
    if tool == Tool::Select {
        // what is selected besides dimensions: the end a typed dimension moves
        let chosen = selection.all();
        if chosen.is_empty()
            || chosen.iter().any(|id| {
                !matches!(
                    doc.model().get(*id).map(|e| &e.kind),
                    Some(ElementKind::Dimension(_))
                )
            })
        {
            state.dim_edit_prefer = chosen;
        }
        if let Some(r) = edit_dimension_value(ui, doc, view, plan, &xf, &response, state, mm) {
            return r;
        }
    }
    if tool == Tool::Select && annotation_drag {
        if let Some(r) = drag_annotation(doc, view, plan, &xf, &response, state, selection, mm) {
            return r;
        }
        let view_def = match doc.model().get(view).map(|e| &e.kind) {
            Some(ElementKind::View(v)) => Some(v.clone()),
            _ => None,
        };
        let leader_drag = matches!(state.anno.grab, Some(crate::annotate::Grab::Leader(_)));
        let snapped = match (&view_def, response.interact_pointer_pos(), leader_drag) {
            (Some(v), Some(p), true) => {
                let snapper = state.snaps.get(&view).map(|s| &s.2);
                let (hp, at, _) = dim_snap(doc, v, kind, snapper, &snap_cfg, &xf, p);
                Some((hp, at))
            }
            _ => None,
        };
        if let Some(r) = crate::annotate::drag(
            doc,
            Some(view),
            view_def.as_ref(),
            &plan.items,
            &xf,
            &response,
            &mut state.anno,
            selection,
            mm,
            snapped,
        ) {
            return r;
        }
    }

    // drag on empty paper to select with a box; with the Footing tool, a
    // box anywhere on a plan puts footings under the walls (Strip) or the
    // columns (Pad) it takes, as Revit's multiple selection does
    let footing_box =
        tool == Tool::Footing && matches!(kind, PaneKind::Plan { .. }) && state.pending.is_none();
    if (tool == Tool::Select && matches!(kind, PaneKind::Plan { .. } | PaneKind::Section { .. }))
        || footing_box
    {
        if response.drag_started_by(egui::PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin());
            if let Some(p0) = origin {
                // as in Revit: a drag starts a box unless it starts on
                // something selected (that drag moves it); grid lines,
                // dimensions and the rest under the press don't stop it
                // (MU19)
                let on_selected = hit_all(&plan.items, xf.to_world(p0), 6.0 / scale as f64, mm)
                    .into_iter()
                    .any(|id| selection.contains(id));
                if !on_selected || footing_box {
                    state.boxsel = Some((p0, response.id));
                    boxsel::trace(p0, true);
                }
            }
        }
        if let Some((p0, _)) = state.boxsel.filter(|b| b.1 == response.id) {
            let now = ui.input(|i| i.pointer.latest_pos()).unwrap_or(p0);
            boxsel::trace(now, false);
            boxsel::draw(&painter, p0, now);
            let ended = response.drag_stopped() || !response.dragged();
            {
                let parts = plan.items.iter().filter_map(|it| {
                    if creabim_geom::plan::is_underlay(it) {
                        return None;
                    }
                    let (lo, hi) = it.bounds()?;
                    // all four corners: a turned site plan turns the box
                    let c = [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)]
                        .map(|p| xf.to_screen(p));
                    Some((it.id(), Rect::from_points(&c)))
                });
                let ids = boxsel::pick(p0, now, parts)
                    .into_iter()
                    .filter(|id| box_selectable(doc, *id));
                if !ended {
                    // what it would take, counted as it is drawn (MU39)
                    if !footing_box {
                        boxsel::draw_count(&painter, now, ids.count());
                    }
                    return None;
                }
                if footing_box {
                    let pad = crate::memberstool::footing_kind(doc.model(), state).at_point();
                    let hosts: Vec<ElementId> = ids
                        .filter(|id| match doc.model().get(*id).map(|e| &e.kind) {
                            Some(ElementKind::Wall(w)) => !pad && w.curtain.is_none(),
                            Some(ElementKind::Column(_)) => pad,
                            _ => false,
                        })
                        .collect();
                    if hosts.is_empty() {
                        state.status = Some(if pad {
                            "The box took no columns: drag it over the columns to put pads under."
                        } else {
                            "The box took no walls: drag it over the walls to put strips under."
                        }
                        .into());
                    }
                    state.want_footings = hosts;
                } else {
                    let ctrl = ui.input(|i| i.modifiers.command);
                    boxsel::apply(selection, ids.collect(), boxsel::combine_with(shift, ctrl));
                    state.boxed = true;
                }
                state.boxsel = None;
            }
            return None;
        }
    }

    // dimension and tag tools in progress
    let view_def = match doc.model().get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => Some(v.clone()),
        _ => None,
    };
    let dim_snapper = state.snaps.get(&view).map(|s| &s.2);
    let dim_guided = match (tool, &view_def, response.hover_pos()) {
        (t, Some(v), Some(p)) if t == Tool::Dimension || crate::annotate::is_tool(t) => {
            Some(dim_snap_guided(
                doc,
                v,
                kind,
                dim_snapper,
                &snap_cfg,
                &xf,
                p,
                &guides,
                state.dim.last().map(|d| d.1.extend(0.0)),
                &snaps::track_points(
                    &state
                        .dim
                        .iter()
                        .map(|d| d.1.extend(0.0))
                        .collect::<Vec<_>>(),
                    &[],
                ),
            ))
        }
        _ => None,
    };
    let dim_hit = dim_guided.as_ref().map(|(h, at, k, _)| (*h, *at, *k));
    let accent = crate::theme::interaction();
    if let Some((_, at, k, used)) = &dim_guided {
        let c = xf.to_screen(*at);
        match k {
            Some(k) if *k != SnapKind::Grid => {
                let from = state.dim.first().map(|d| xf.to_screen(d.1));
                let hit = snaps::Guided {
                    snap: snaps::Snap {
                        p: at.extend(0.0),
                        kind: *k,
                        host: None,
                    },
                    align: None,
                    guides: used.clone(),
                };
                snaps::draw_guides(&painter, &pane_project, &guides, used);
                snaps::draw_guided(&painter, &pane_project, &hit, &guides, from);
                if response.hovered() && !used.is_empty() {
                    state.hover_guide = guides.get(used[0]).map(|g| (view, *g));
                }
            }
            _ => {
                painter.circle_stroke(c, 5.0, Stroke::new(1.5, accent));
            }
        }
    }
    let dim_hover = dim_hit.map(|(h, at, _)| (h, at));
    // the way a linear dimension measures: as set, held with Shift, or
    // picked from where its line is going
    let dim_axis = match (state.dim.as_slice(), response.hover_pos()) {
        ([(_, a), (_, b)], Some(h)) => {
            let picked = state
                .dim_axis
                .unwrap_or_else(|| creabim_core::DimAxis::pick(*a, *b, xf.to_world(h)));
            if shift {
                *state.dim_lock.get_or_insert(picked)
            } else {
                state.dim_lock = None;
                picked
            }
        }
        _ => {
            state.dim_lock = None;
            state.dim_axis.unwrap_or_default()
        }
    };
    let dim_look = annotate::look_of(doc.model(), state.anno.dim_style, None);
    if crate::annotate::is_tool(tool) {
        let raw = response.hover_pos().map(|p| xf.to_world(p));
        crate::annotate::preview(
            &painter,
            &xf,
            tool,
            &state.anno,
            dim_hover.map(|h| h.1),
            raw,
            &plan.items,
            6.0 / scale as f64,
            mm,
        );
    }
    match (state.dim.as_slice(), dim_hover, response.hover_pos()) {
        // a chain grows by its points: the new point shows on its line
        ([_], Some((_, _)), _) if state.chain_dim.is_some() => {}
        ([(_, a)], Some((_, b)), _) if a.distance(b) > 1e-6 => {
            preview_dimension(&painter, &xf, *a, b, dim_axis, 0.0, &dim_look, mm, accent);
        }
        ([(_, a), (_, b)], _, Some(h)) => {
            let off = dim_offset(dim_axis, *a, *b, xf.to_world(h));
            preview_dimension(&painter, &xf, *a, *b, dim_axis, off, &dim_look, mm, accent);
            let what = if state.dim_lock.is_some() {
                format!("{} (held by Shift)", dim_axis.label())
            } else if state.dim_axis.is_some() {
                dim_axis.label().to_string()
            } else {
                format!("{} (Shift holds it)", dim_axis.label())
            };
            painter.text(
                h + Vec2::new(14.0, 16.0),
                egui::Align2::LEFT_TOP,
                what,
                egui::FontId::proportional(12.0),
                accent,
            );
        }
        _ => {}
    }
    if let (Tool::Tag, Some(host), Some(h)) = (tool, state.tag_host, response.hover_pos()) {
        if let Some(v) = &view_def {
            if let Some(proj) = annotate::Projector::of(doc.model(), v) {
                if let Some(c) = annotate::centre(doc.model(), host) {
                    let c = proj.project(c);
                    let t = new_tag(doc.model(), view, host, c, xf.to_world(h), state);
                    let (text, round) = annotate::tag_reads(doc.model(), &t);
                    let item = PlanItem::Tag {
                        id: host,
                        anchor: c + t.end.unwrap_or(DVec2::ZERO),
                        at: xf.to_world(h),
                        elbow: None,
                        text,
                        round,
                        look: annotate::look_of(doc.model(), None, None),
                    };
                    draw_item(&painter, &xf, &item, true, mm);
                }
            }
        }
    }

    // the element a click would place, as a ghost (A7-4)
    if let (PaneKind::Plan { level }, Some(h), true) = (kind, hover_world, response.hovered()) {
        if crate::ghost::shows(tool) {
            // the interaction colour, as the 3D view's ghost (MU39)
            let accent = accent_selected();
            match crate::ghost::cached(doc.model(), level, tool, h, state) {
                Some(g) => {
                    crate::ghost::draw(&painter, &|p| Some(xf.to_screen(p.truncate())), &g, accent);
                    state.ghost_now = Some((state.pane_now, g));
                }
                None if matches!(tool, Tool::Door | Tool::Window | Tool::Niche)
                    || (tool == Tool::Opening && state.members.hole_host == 1) =>
                {
                    if let Some(at) = response.hover_pos() {
                        let look =
                            crate::handles::PillLook::of(&crate::theme::Palette::of(ui.ctx()));
                        crate::handles::plain_pill(
                            &painter,
                            at + Vec2::new(16.0, 18.0),
                            "Move onto a wall",
                            &look,
                        );
                    }
                }
                None => {}
            }
        }
    }
    if !draw_dims.is_empty() {
        let dark = crate::theme::Palette::of(ui.ctx()).dark;
        crate::drawdims::draw(&painter, &xf, &draw_dims, &state.draw_dims, dark);
    }
    // Space turns the elevator about to be placed
    if tool == Tool::Lift
        && response.hovered()
        && ui.input(|i| !i.modifiers.command && i.key_pressed(egui::Key::Space))
        && !ui.ctx().egui_wants_keyboard_input()
    {
        state.members.lift.turn();
    }
    // the object about to be placed, under the pointer
    if let (Tool::Object, PaneKind::Plan { level }, Some(h)) = (tool, kind, hover_world) {
        if ui.input(|i| !i.modifiers.command && i.key_pressed(egui::Key::Space))
            && !ui.ctx().egui_wants_keyboard_input()
        {
            state.objects.rotation = (state.objects.rotation + 90.0).rem_euclid(360.0);
        }
        crate::objecttool::preview(
            &painter,
            &|p| Some(xf.to_screen(p.truncate())),
            doc.model(),
            level,
            h,
            state,
            false,
        );
    }
    // a callout's box or a detail component being drawn, and Enter to
    // finish the component
    if tool == Tool::Callout || crate::detailtool::drafts(tool) {
        crate::detailtool::follow(state, view, hover_world);
        crate::detailtool::preview(
            doc.model(),
            &painter,
            &xf,
            tool,
            state,
            view,
            hover_world,
            mm,
        );
        let enter = response.hovered()
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
            && !ui.ctx().egui_wants_keyboard_input();
        // a double-click finishes too (its first click put the last point)
        let space = response.hovered()
            && ui.input(|i| !i.modifiers.command && i.key_pressed(egui::Key::Space))
            && !ui.ctx().egui_wants_keyboard_input();
        if tool == Tool::Detail
            && space
            && state.details.kind == creabim_core::DetailKind::Membrane
            && state.details.view == Some(view)
            && !state.details.path.is_empty()
        {
            state.details.swap = !state.details.swap;
            state.status = Some("The membrane goes on the other side.".into());
        }
        // Space turns the arc being drawn round the other way
        if tool == Tool::Circle
            && space
            && state.details.view == Some(view)
            && state.details.path.len() == 3
        {
            state.details.swap = !state.details.swap;
            state.status = Some("The arc goes round the other way.".into());
        }
        let double = response.double_clicked() && crate::detailtool::finishable(state);
        if crate::detailtool::drafts(tool)
            && ((enter && !tracker_enter) || double)
            && state.details.view == Some(view)
        {
            if let Err(e) = crate::detailtool::finish(doc, state, selection) {
                return Some(e.to_string());
            }
            // the double-click's second click is not a new path's first
            if double {
                return None;
            }
        }
    }
    // walls being drawn: Enter ends them, C closes them, Backspace takes
    // one back; and a smooth outline ends on Enter or a double-click
    if let (PaneKind::Plan { level }, true, false) = (kind, response.hovered(), tracker_enter) {
        if let Some(e) = crate::drawways::wall_keys(ui.ctx(), doc, level, state, selection) {
            return Some(e.to_string());
        }
        if let Some(e) = crate::slabtool::shape_keys(
            ui.ctx(),
            doc,
            level,
            response.double_clicked(),
            state,
            selection,
        ) {
            return Some(e.to_string());
        }
    }
    // a gutter traced: Enter hangs it
    if let (Tool::Gutter | Tool::Soffit, PaneKind::Plan { level }) = (tool, kind) {
        let enter = response.hovered()
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
            && !ui.ctx().egui_wants_keyboard_input();
        if enter && !state.members.flashing.trace.is_empty() {
            let done = if tool == Tool::Soffit {
                crate::soffitui::finish(doc, level, state, selection)
            } else {
                crate::flashingui::finish_gutter(doc, level, state, selection)
            };
            if let Err(e) = done {
                return Some(e.to_string());
            }
        }
    }
    // the Pipe tool: Page Up / Page Down raise or lower the height by
    // 5 cm, while a run is drawn the next click rising or dropping there
    // first (George 2026-11-30)
    if tool == Tool::Pipe && response.hovered() && !ui.ctx().egui_wants_keyboard_input() {
        let step = ui.input(|i| {
            if i.key_pressed(egui::Key::PageUp) {
                0.05
            } else if i.key_pressed(egui::Key::PageDown) {
                -0.05
            } else {
                0.0
            }
        });
        if step != 0.0 {
            let d = &state.members.pipe;
            let now = d.rise().map_or(d.z_now(), |r| r.1);
            let to = ((now + step) * 1000.0).round() / 1000.0;
            crate::memberstool::set_option(state, "member.pipe_height", to);
            state.status = Some(format!("Z {} m", crate::i18n::num(to, 3)));
        }
    }
    // the Pipe tool over a riser: which of its points a click takes,
    // before the click (George 2026-11-30)
    if let (Tool::Pipe, PaneKind::Plan { level }, Some(b)) = (tool, kind, hover_world) {
        if let Some(text) = crate::pipesui::hover_text(
            doc.model(),
            level,
            b,
            &state.members.pipe,
            state.pending.is_some(),
        ) {
            let at = xf.to_screen(b);
            let font = egui::FontId::proportional(12.0);
            let galley = painter.layout_no_wrap(text, font, egui::Color32::BLACK);
            let mut pos = at + Vec2::new(14.0, -22.0 - galley.size().y);
            // kept inside the pane: left of the pointer by its right edge
            let clip = painter.clip_rect();
            if pos.x + galley.size().x + 4.0 > clip.right() {
                pos.x = at.x - 14.0 - galley.size().x;
            }
            pos.x = pos.x.max(clip.left() + 4.0);
            pos.y = pos.y.max(clip.top() + 4.0);
            let back = egui::Rect::from_min_size(pos, galley.size()).expand(3.0);
            painter.rect_filled(back, 3.0, egui::Color32::from_rgb(255, 244, 200));
            painter.galley(pos, galley, egui::Color32::BLACK);
        }
    }
    // a sweep traced: its band (the profile's width either side of the
    // path) as a ghost, and its section at the pointer, so a wrong profile
    // shows at once (MU37)
    if let (Tool::Sweep, PaneKind::Plan { .. }, Some(b)) = (tool, kind, hover_world) {
        let (prof, name) = state.parts.sweep_profile(doc.model(), 0.2);
        if !prof.is_empty() {
            let lo = prof.iter().map(|p| p.x).fold(f64::MAX, f64::min);
            let hi = prof.iter().map(|p| p.x).fold(f64::MIN, f64::max);
            let mut path = state.parts.path.clone();
            path.push(b);
            let ghost = crate::theme::interaction();
            for w in path.windows(2) {
                let d = (w[1] - w[0]).normalize_or_zero();
                if d == DVec2::ZERO {
                    continue;
                }
                let n = d.perp();
                let band = [w[0] + n * lo, w[1] + n * lo, w[1] + n * hi, w[0] + n * hi];
                let pts: Vec<Pos2> = band.iter().map(|p| xf.to_screen(*p)).collect();
                painter.add(egui::Shape::convex_polygon(
                    pts,
                    ghost.gamma_multiply(0.15),
                    Stroke::new(1.0, ghost.gamma_multiply(0.7)),
                ));
            }
            // the section itself, small, by the pointer
            let span = prof
                .iter()
                .fold((f64::MAX, f64::MIN, f64::MAX, f64::MIN), |a, p| {
                    (a.0.min(p.x), a.1.max(p.x), a.2.min(p.y), a.3.max(p.y))
                });
            let size = (span.1 - span.0).max(span.3 - span.2).max(1e-6);
            let k = 42.0 / size;
            let at = xf.to_screen(b) + Vec2::new(26.0, 26.0);
            let box_r = Rect::from_min_size(at, Vec2::splat(50.0));
            let pal = crate::theme::Palette::of(ui.ctx());
            painter.rect(
                box_r,
                6.0,
                pal.panel,
                Stroke::new(1.0, pal.border),
                egui::StrokeKind::Inside,
            );
            let mid = DVec2::new((span.0 + span.1) / 2.0, (span.2 + span.3) / 2.0);
            let sec: Vec<Pos2> = prof
                .iter()
                .map(|p| {
                    box_r.center()
                        + Vec2::new(((p.x - mid.x) * k) as f32, (-(p.y - mid.y) * k) as f32)
                })
                .collect();
            painter.add(egui::Shape::closed_line(sec, Stroke::new(1.2, pal.text)));
            painter.text(
                box_r.center_bottom() + Vec2::new(0.0, 3.0),
                egui::Align2::CENTER_TOP,
                name,
                egui::FontId::proportional(10.5),
                pal.muted,
            );
        }
    }
    // Measure (George 2026-12-08): the distance being measured, or the
    // last one measured in this view, with its run across and up
    if tool == Tool::Measure && matches!(kind, PaneKind::Plan { .. } | PaneKind::Section { .. }) {
        let line = match (state.pending, hover_world) {
            (Some(a), Some(b)) => Some((a, b)),
            _ => state.measured.filter(|m| m.0 == view).map(|m| (m.1, m.2)),
        };
        if let Some((a, b)) = line {
            let pal = crate::theme::Palette::of(ui.ctx());
            draw_measure(&painter, &|p| xf.to_screen(p), a, b, &pal);
        }
    } else if tool != Tool::Measure {
        state.measured = None;
    }
    // the walls or the whole shape the pointer would make now
    if let (PaneKind::Plan { level }, true) = (
        kind,
        tool == Tool::Wall || tool.draws_path() || tool.draws_outline(),
    ) {
        let at = |p: DVec2| Some(xf.to_screen(p));
        crate::drawways::draw_marks(&painter, &at, state, hover_world);
        if let Some(p) = hover_world {
            if let Some(g) = crate::drawways::ghost(state, state.pending, p) {
                let walls: Vec<Wall> = g
                    .paths
                    .iter()
                    .filter(|_| tool == Tool::Wall)
                    .filter_map(|path| {
                        crate::drawways::walls_along(doc.model(), level, state, path.clone()).ok()
                    })
                    .flatten()
                    .collect();
                if let (PaneKind::Plan { level }, [path]) = (kind, &g.paths[..]) {
                    let flat = |q: glam::DVec3| at(q.truncate());
                    crate::massui::preview(
                        &painter,
                        &flat,
                        doc.model(),
                        level,
                        state,
                        &path.line(),
                    );
                }
                crate::drawways::draw_ghost(&painter, &at, &g, Some(&walls), p);
            }
        }
    }
    // preview of the tool in progress
    if let (Some(a), Some(b)) = (state.pending, hover_world) {
        let accent = Stroke::new(1.5, crate::theme::interaction());
        match tool {
            Tool::Level => {
                let end = DVec2::new(b.x, a.y);
                painter.extend(egui::Shape::dashed_line(
                    &[xf.to_screen(a), xf.to_screen(end)],
                    accent,
                    10.0,
                    4.0,
                ));
                painter.text(
                    xf.to_screen(end) + Vec2::new(8.0, -6.0),
                    egui::Align2::LEFT_BOTTOM,
                    crate::units::elevation(a.y),
                    egui::FontId::proportional(13.0),
                    accent.color,
                );
            }
            Tool::Wall
            | Tool::Section
            | Tool::Elevation
            | Tool::Grid
            | Tool::Beam
            | Tool::Pipe
            | Tool::Stair
            | Tool::Escalator
            | Tool::Ramp
            | Tool::RetainingWall
            | Tool::Fence
            | Tool::Railing
            | Tool::Footing
            | Tool::Gutter
            | Tool::Soffit
            | Tool::RoomSeparator
            | Tool::Tiling => {
                let level = match kind {
                    PaneKind::Plan { level } => Some(level),
                    _ => None,
                };
                crate::memberstool::preview(
                    &painter,
                    &|p| Some(xf.to_screen(p.truncate())),
                    doc.model(),
                    level,
                    tool,
                    state,
                    a.extend(0.0),
                    b.extend(0.0),
                );
                // an arc or a whole shape of walls draws its own ghost
                // below: no straight line to the pointer, which read as a
                // straight wall (MU40)
                let shape = (tool == Tool::Wall || tool.draws_path())
                    && crate::drawways::ghost(state, Some(a), b).is_some();
                if shape {
                    // drawn below, with the whole shapes of outlines
                } else {
                    painter.line_segment([xf.to_screen(a), xf.to_screen(b)], accent);
                }
                if shape {
                } else if tool == Tool::Wall && matches!(kind, PaneKind::Plan { .. }) {
                    // the wall's faces about the line it is drawn along
                    if let Some(faces) = wall_preview(doc.model(), state, a, b) {
                        let thin = Stroke::new(1.0, accent.color);
                        for (p, q) in faces {
                            painter.line_segment([xf.to_screen(p), xf.to_screen(q)], thin);
                        }
                    }
                    // its angles to the walls it meets (George 2026-12-02)
                    if let (PaneKind::Plan { level }, true) = (kind, a.distance(b) > 1e-3) {
                        let w = new_wall(doc.model(), level, state, a, b);
                        let angles = creabim_core::walls::corner_angles(doc.model(), None, &w);
                        let dark = crate::theme::Palette::of(ui.ctx()).dark;
                        crate::tempdims::draw_angles(&painter, &xf, &angles, dark);
                    }
                }
                if !shape {
                    painter.text(
                        xf.to_screen((a + b) / 2.0) + Vec2::new(0.0, -12.0),
                        egui::Align2::CENTER_BOTTOM,
                        crate::units::len(a.distance(b)),
                        egui::FontId::proportional(13.0),
                        accent.color,
                    );
                }
            }
            t if t.draws_outline() => {
                // its whole shape, with its size, is drawn below (George
                // 2026-12-03: a parking space could not be drawn to size)
                if let (Tool::Paving | Tool::Terrain, PaneKind::Plan { level }) = (t, kind) {
                    let dims = crate::tempdims::from_house(doc.model(), level, b, state.temp_ref);
                    let dark = crate::theme::Palette::of(ui.ctx()).dark;
                    crate::tempdims::draw_from_house(&painter, &xf, &dims, dark);
                }
            }
            Tool::Guide => {
                let (through, dir, text) = match state.guide_edge {
                    Some((e0, e1)) => {
                        let d = (e1 - e0).normalize_or_zero();
                        let off = (b - e0).perp_dot(d).abs();
                        (b, d, crate::units::len(off))
                    }
                    None => {
                        let d = (b - a).normalize_or_zero();
                        let deg = d.y.atan2(d.x).to_degrees().rem_euclid(180.0);
                        (a, d, format!("{deg:.1}°"))
                    }
                };
                let reach = rect.width().max(rect.height()) as f64 / xf.scale as f64;
                painter.extend(egui::Shape::dashed_line(
                    &[
                        xf.to_screen(through - dir * reach),
                        xf.to_screen(through + dir * reach),
                    ],
                    accent,
                    10.0,
                    5.0,
                ));
                painter.text(
                    xf.to_screen(b) + Vec2::new(12.0, -12.0),
                    egui::Align2::LEFT_BOTTOM,
                    text,
                    egui::FontId::proportional(13.0),
                    accent.color,
                );
            }
            _ => {}
        }
    }
    if let (Some(s), PaneKind::Plan { .. } | PaneKind::Section { .. }, false) =
        (tool_snap, kind, shift)
    {
        if tool != Tool::Select && !tool.is_annotation() {
            let from = state
                .pending
                .or(sketch_last.map(from_pane))
                .map(|a| xf.to_screen(a));
            let at = xf.to_screen(s.p.truncate());
            match &tracked {
                Some(t) if !t.guides.is_empty() => {
                    snaps::draw_guides(&painter, &pane_project, &guides, &t.guides);
                    snaps::draw_guided(&painter, &pane_project, t, &guides, from);
                }
                _ => snaps::draw_tracked(&painter, &pane_project, s, tool_align, at, from),
            }
        }
    }
    if let Some(p) = hover_world {
        if tool != Tool::Select && !tool.is_annotation() {
            painter.circle_stroke(
                xf.to_screen(p),
                4.0,
                Stroke::new(1.0, crate::theme::interaction()),
            );
        }
    }

    // Shift+right-click places the pivot cursor
    if let (Some(space), true, true, Some(p)) = (
        space,
        response.secondary_clicked(),
        shift,
        response.interact_pointer_pos(),
    ) {
        let level_z = match kind {
            PaneKind::Plan { level } => doc.model().level(level).map_or(0.0, |l| l.elevation),
            _ => 0.0,
        };
        let w = hover_world.unwrap_or_else(|| xf.to_world(p));
        let c = pane_to_model(space, w, level_z);
        state.cursor = Some(c);
        state.pivot = modal::Pivot::Cursor;
        state.status = Some(format!(
            "Pivot cursor at {:.2}, {:.2}, {:.2}. Rotate and scale now turn about it.",
            c.x, c.y, c.z
        ));
        return None;
    }
    if let (Some(space), Some(c)) = (space, state.cursor) {
        draw_cursor(&painter, xf.to_screen(model_to_pane(space, c)));
    }
    let right = response.secondary_clicked() && !shift;
    let esc = esc_once(ui.ctx());
    // a detail path that can be made is finished, never dropped
    if crate::detailtool::drafts(tool)
        && (esc || right)
        && state.details.view == Some(view)
        && crate::detailtool::keep(doc, state, selection)
    {
        return None;
    }
    // Esc drops the command; with none under way it selects nothing
    if esc && !state.escape() && state.edit.is_none() && selection.is_some() {
        selection.clear();
        state.status = Some("Nothing selected.".into());
    }
    let menu = right && !state.step_back() && tool == Tool::Select;
    if menu {
        // right-click on something not yet selected selects it first
        if let Some(p) = response.interact_pointer_pos() {
            let raw = xf.to_world(p);
            let hit = state
                .hover
                .as_ref()
                .and_then(|h| h.at(pane, p))
                .or_else(|| hit_test(&plan.items, raw, 6.0 / scale as f64, mm))
                .or_else(|| ray_pick(doc, view, kind, raw));
            if let Some(id) = hit.filter(|id| !selection.contains(*id)) {
                selection.only(id);
            }
            let level_z = match kind {
                PaneKind::Plan { level } => doc.model().level(level).map_or(0.0, |l| l.elevation),
                _ => 0.0,
            };
            let w = hover_world.unwrap_or(raw);
            state.menu_at = space.map(|space| pane_to_model(space, w, level_z));
        }
    }
    if tool == Tool::Select && state.modal.is_none() && state.web_menus {
        if menu {
            state.menu_request = response.interact_pointer_pos();
        }
    } else if tool == Tool::Select && state.modal.is_none() {
        let n = selection.len();
        let at = state.menu_at;
        response.context_menu(|ui| {
            if let Some(c) = crate::commands::context_menu(ui, n) {
                match c.modal() {
                    Some(m) => state.armed = Some(m),
                    None => state.commands.push((c, at)),
                }
            }
        });
    }
    if let (PaneKind::Section { .. }, Some(a), Some(b)) = (kind, state.pending, hover_world) {
        if matches!(tool, Tool::Section | Tool::Elevation) {
            preview_cross_section(&painter, &xf, a, b, accent);
        }
        // a member up a wall seen (a bracing rod): its axis
        if tool == Tool::Beam && state.members.framing.is_some() {
            painter.line_segment(
                [xf.to_screen(a), xf.to_screen(b)],
                Stroke::new(2.0, crate::theme::interaction()),
            );
        }
    }

    // Fill room: what a click would fill, or where the walls are open
    if let (PaneKind::Plan { level }, Some(p), Some(at), true) = (
        kind,
        hover_world,
        response.hover_pos(),
        crate::fillpreview::on(state),
    ) {
        let look = crate::fillpreview::cached(&mut state.fill_look, doc, level, tool, p).clone();
        let units = doc.model().units();
        crate::fillpreview::draw(&painter, &xf, &look, at, &units, tool);
    }
    // the host a click would go on, and what it would make there
    if let (Some(h), Some(at)) = (host, response.hover_pos()) {
        if hovered != Some(h) {
            draw_hover(&painter, &xf, &plan.items, h, mm);
        }
        let mut text = crate::i18n::tr(&crate::memberstool::host_preview(
            doc.model(),
            state,
            tool,
            h,
        ));
        if host_hits.len() > 1 {
            let i = state.host_cycle % host_hits.len();
            text += &format!("   {}/{} · Tab", i + 1, host_hits.len());
        }
        let look = crate::handles::PillLook::of(&crate::theme::Palette::of(ui.ctx()));
        crate::handles::plain_pill(&painter, at + Vec2::new(16.0, 18.0), &text, &look);
    }
    // the tracker's pill by the pointer
    if let (Some(aim), Some(a), Some(b), Some(at)) = (
        aim,
        state.pending.or(detail_last),
        hover_world,
        response.hover_pos(),
    ) {
        let look = crate::handles::PillLook::of(&crate::theme::Palette::of(ui.ctx()));
        crate::tracker::draw(
            &painter,
            at,
            &state.tracker,
            &aim.fields(b),
            &snap_cfg.step_label(),
            &look,
        );
        // a line or polyline drawn: its segment's length by its middle,
        // as a wall's (George 2026-12-08)
        if matches!(tool, Tool::Line | Tool::Polyline) && a.distance(b) > 1e-6 {
            painter.text(
                xf.to_screen((a + b) / 2.0) + Vec2::new(0.0, -12.0),
                egui::Align2::CENTER_BOTTOM,
                crate::units::len(a.distance(b)),
                egui::FontId::proportional(13.0),
                crate::theme::interaction(),
            );
        }
    }

    let mut error = None;
    // a typed length places the Line or Polyline tool's next point
    if let (true, Some(p), true) = (tracker_enter, hover_world, detail_last.is_some()) {
        state.tracker.clear();
        if let Err(e) = crate::detailtool::detail_click(doc, view, p, p, 1e-6, state, selection) {
            error = Some(e.to_string());
        }
    } else if let (true, Some(p), PaneKind::Plan { level }) = (tracker_enter, hover_world, kind) {
        state.tracker.clear();
        if let Err(e) = plan_tool(doc, level, tool, p, state, selection) {
            error = Some(e.to_string());
        }
    } else if let (true, Some(p), PaneKind::Plan { level }) = (draw_enter, hover_world, kind) {
        // a typed distance from the construction places the point
        state.draw_dims.clear();
        let placed = if crate::detailtool::drafts(tool) {
            crate::detailtool::detail_click(doc, view, p, p, 1e-6, state, selection)
        } else {
            plan_tool(doc, level, tool, p, state, selection)
        };
        if let Err(e) = placed {
            error = Some(e.to_string());
        }
    }
    // Calibrate: two clicks on the reference, then its distance (MU19);
    // right-click or Esc stops it (MU23)
    if (state.calibrate.is_some() || state.stretch.is_some())
        && (response.secondary_clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)))
    {
        state.calibrate = None;
        state.stretch = None;
        state.status = Some("Scale by two points cancelled.".into());
        return None;
    }
    // files dropped on the view: pictures and DXF drawings become
    // references here, at the pointer (MU23)
    let drops: Vec<std::path::PathBuf> = ui.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_path_buf())
            .filter(|p| !p.as_os_str().is_empty())
            .collect()
    });
    if !drops.is_empty() && response.contains_pointer() {
        let at = hover_world.unwrap_or(xf.center);
        for p in drops {
            state.dropped.push((view, at, p));
        }
    }
    // Align: two clicks on the reference, two on the model (MU23)
    if state.align_ref.is_some()
        && (response.secondary_clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)))
    {
        state.align_ref = None;
        state.status = Some("Align cancelled.".into());
        return None;
    }
    if let Some((rid, pts)) = state.align_ref.as_mut() {
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        let ink = |i: usize| {
            if i < 2 {
                accent_selected()
            } else {
                GUIDE_COLOR
            }
        };
        for (i, q) in pts.iter().enumerate() {
            painter.circle_stroke(xf.to_screen(*q), 5.0, Stroke::new(1.5, ink(i)));
        }
        if pts.len() == 2 {
            painter.line_segment(
                [xf.to_screen(pts[0]), xf.to_screen(pts[1])],
                Stroke::new(1.5, accent_selected()),
            );
        }
        if let Some(h) = hover_world {
            painter.circle_stroke(xf.to_screen(h), 4.0, Stroke::new(1.0, ink(pts.len())));
            if pts.len() % 2 == 1 {
                let a = pts[pts.len() - 1];
                painter.line_segment(
                    [xf.to_screen(a), xf.to_screen(h)],
                    Stroke::new(1.0, ink(pts.len())),
                );
            }
        }
        if response.clicked() {
            if let Some(q) = hover_world {
                pts.push(q);
            }
            state.status = Some(
                match pts.len() {
                    1 => "Align: a second point on the reference, along the line to lay down.",
                    2 => {
                        "Align: now the first point of the line it lies along (the model, a guide)."
                    }
                    3 => "Align: the second point of that line.",
                    _ => "",
                }
                .into(),
            );
            if pts.len() >= 4 {
                let (id, p) = (*rid, pts.clone());
                state.align_ref = None;
                state.aligned = Some((id, [p[0], p[1], p[2], p[3]]));
            }
        }
        return None;
    }
    // Clip: two opposite corners of what to keep of the reference
    if state.clip_ref.is_some()
        && (response.secondary_clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)))
    {
        state.clip_ref = None;
        state.status = Some("Clip cancelled.".into());
        return None;
    }
    if let Some((rid, pts)) = state.clip_ref.as_mut() {
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if let (Some(a), Some(h)) = (pts.first(), hover_world) {
            let r = egui::Rect::from_two_pos(xf.to_screen(*a), xf.to_screen(h));
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(1.5, accent_selected()),
                egui::StrokeKind::Middle,
            );
        } else if let Some(h) = hover_world {
            painter.circle_stroke(xf.to_screen(h), 4.0, Stroke::new(1.0, accent_selected()));
        }
        if response.clicked() {
            if let Some(q) = hover_world {
                pts.push(q);
            }
            if pts.len() >= 2 {
                state.clipped = Some((*rid, pts[0], pts[1]));
                state.clip_ref = None;
            } else {
                state.status = Some("Clip: click the opposite corner.".into());
            }
        }
        return None;
    }
    if let Some(st) = state.stretch.as_mut() {
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        let accent = accent_selected();
        let base = xf.to_screen(st.base);
        painter.circle_filled(base, 4.0, accent);
        painter.circle_stroke(xf.to_screen(st.from), 5.0, Stroke::new(1.5, accent));
        painter.line_segment(
            [base, xf.to_screen(st.from)],
            Stroke::new(1.0, accent.gamma_multiply(0.5)),
        );
        if let Some(h) = hover_world {
            let d = st.base.distance(h);
            st.live = Some(d);
            let at = xf.to_screen(h);
            painter.line_segment([base, at], Stroke::new(1.5, accent));
            painter.circle_stroke(at, 4.0, Stroke::new(1.0, accent));
            painter.text(
                at + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                format!(
                    "{}  (× {:.3})",
                    crate::units::len(d),
                    d / st.picked().max(1e-9)
                ),
                egui::FontId::proportional(13.0),
                accent,
            );
        }
        // only its outline follows; the picture is drawn again once, at
        // the click or Enter (George, 2026-11-29: redrawing it every
        // frame was too slow)
        if let Some(o) = st.typed.or(st.live).and_then(|d| st.outline(d)) {
            let pts: Vec<Pos2> = o.iter().map(|p| xf.to_screen(*p)).collect();
            painter.add(egui::Shape::closed_line(pts, Stroke::new(1.5, accent)));
        }
        if response.clicked() && hover_world.is_some() {
            state.stretch_click = true;
        }
        return None;
    }
    if let Some((rid, pts)) = state.calibrate.as_mut() {
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        // where the next click goes, before the first too (MU23)
        if let (Some(h), true) = (hover_world, pts.is_empty()) {
            painter.circle_stroke(xf.to_screen(h), 4.0, Stroke::new(1.0, accent_selected()));
        }
        for q in pts.iter() {
            painter.circle_filled(xf.to_screen(*q), 4.0, accent_selected());
        }
        if let (Some(a), Some(h)) = (pts.first(), hover_world) {
            painter.line_segment(
                [xf.to_screen(*a), xf.to_screen(h)],
                Stroke::new(1.0, accent_selected()),
            );
        }
        if response.clicked() {
            if let Some(q) = hover_world {
                if pts.first().is_none_or(|a| a.distance(q) > 1e-4) {
                    pts.push(q);
                }
            }
            if pts.len() >= 2 {
                let (rid, a, b) = (*rid, pts[0], pts[1]);
                state.calibrate = None;
                state.stretch = crate::refscale::RefStretch::new(doc, rid, a, b);
                state.status = Some(
                    "Scale by two points: move the pointer and click where the second point goes, or type the real distance between the two points and press Enter. Esc cancels."
                        .into(),
                );
            } else if !pts.is_empty() {
                state.status = Some(
                    "Scale by two points: click a second point on the underlay (one whose distance from the base point you know)."
                        .into(),
                );
            }
        }
        return None;
    }
    if response.clicked() {
        state.tracker.clear();
        state.draw_dims.clear();
        let p = hover_world?;
        let at = response.interact_pointer_pos().unwrap_or_default();
        let raw = xf.to_world(at);
        // what is pre-selected there (Tab may have moved past the first);
        // else linework first (edges, symbols), then what the view ray hits
        let hover_pick = state.hover.as_mut().and_then(|h| {
            h.list = false;
            h.at(pane, at)
        });
        let picked = || {
            hover_pick
                .or_else(|| hit_test(&plan.items, raw, 6.0 / scale as f64, mm))
                .or_else(|| ray_pick(doc, view, kind, raw))
        };
        let result = match (kind, tool) {
            (_, Tool::Select) => {
                let under = picked();
                // a double-click on the selected element opens it in Edit mode
                if response.double_clicked()
                    && !shift
                    && under.is_some()
                    && under == selection.active
                {
                    if let Some(id) = under {
                        // a callout, section or elevation mark opens its view
                        let is_view = matches!(
                            doc.model().get(id).map(|e| &e.kind),
                            Some(ElementKind::View(_))
                        );
                        if is_view && id != view {
                            state.want_view = Some(id);
                        } else {
                            state.status =
                                Some(crate::editmode::enter(doc.model(), id, &mut state.edit));
                        }
                    }
                    return None;
                }
                match (under, shift) {
                    (Some(id), true) => selection.toggle(id),
                    (None, true) => {}
                    (id, false) => selection.set(id),
                }
                Ok(())
            }
            (_, Tool::Dimension) => match (dim_hover, &view_def) {
                (Some(hp), Some(_)) => {
                    let lines: Vec<(DVec2, DVec2, f64)> = plan
                        .items
                        .iter()
                        .filter_map(|it| match it {
                            PlanItem::Dimension { a, b, offset, .. } => Some((*a, *b, *offset)),
                            _ => None,
                        })
                        .collect();
                    let tol = 8.0 / xf.scale as f64;
                    dimension_tool(doc, view, hp, raw, dim_axis, state, selection, &lines, tol)
                }
                _ => Ok(()),
            },
            (PaneKind::Axonometric, Tool::Align) => {
                let under = align_under.unwrap_or_default();
                state.status = Some(crate::align3d::click(
                    doc,
                    &mut state.align,
                    &under,
                    selection,
                ));
                Ok(())
            }
            (PaneKind::Plan { .. }, Tool::Trim) => {
                let (tx, msg) = crate::trimtool::click(
                    doc.model(),
                    &mut state.trim,
                    &plan.items,
                    raw,
                    6.0 / scale as f64,
                );
                state.status = Some(match tx.map(|tx| doc.commit(tx)) {
                    Some(Err(e)) => format!("Couldn't do that: {e}"),
                    _ => msg,
                });
                Ok(())
            }
            (_, Tool::Trim) => {
                state.status = Some(crate::i18n::tr("Trim/Extend works in plans.").to_string());
                Ok(())
            }
            (_, Tool::Align) => crate::aligntool::click(
                doc,
                view,
                kind,
                &plan.items,
                &centre_lines,
                raw,
                tool_snap.filter(|_| !shift),
                6.0 / scale as f64,
                mm,
                state,
                selection,
            ),
            (_, Tool::Tag) => tag_tool(doc, view, &view_def, picked(), raw, state, selection),
            (PaneKind::Plan { .. } | PaneKind::Section { .. }, Tool::Measure) => {
                match state.pending.take() {
                    None => {
                        state.pending = Some(p);
                        state.measured = None;
                        state.status = Some(crate::i18n::tr(
                            "Measure: click the second point. Esc cancels.",
                        ));
                    }
                    Some(a) => {
                        state.measured = Some((view, a, p));
                        state.status = Some(format!(
                            "{} {}. {}",
                            crate::i18n::tr("Measured:"),
                            measure_text(a, p),
                            crate::i18n::tr("Click again for a new measurement."),
                        ));
                    }
                }
                Ok(())
            }
            (PaneKind::Plan { .. } | PaneKind::Section { .. }, Tool::Callout) => {
                // the new callout is selected where it was drawn; its view
                // opens from Properties or with a double-click
                crate::detailtool::callout_click(doc, view, p, state, selection).map(|_| ())
            }
            (PaneKind::Plan { .. } | PaneKind::Section { .. }, t)
                if crate::detailtool::drafts(t) =>
            {
                crate::detailtool::detail_click(
                    doc,
                    view,
                    p,
                    raw,
                    4.0 / xf.scale as f64,
                    state,
                    selection,
                )
            }
            (_, t) if crate::annotate::is_tool(t) => match &view_def {
                Some(v) => crate::annotate::click(
                    doc,
                    view,
                    v,
                    t,
                    dim_hit,
                    raw,
                    &plan.items,
                    6.0 / scale as f64,
                    &mut state.anno,
                    selection,
                )
                .map(|msg| {
                    if !msg.is_empty() {
                        state.status = Some(msg);
                    }
                }),
                None => Ok(()),
            },
            (PaneKind::Section { start, end }, _) => {
                section_tool(doc, start, end, tool, p, picked(), state, selection)
            }
            (PaneKind::Plan { level }, tool) => {
                if tool == Tool::Guide && state.pending.is_none() {
                    state.guide_edge = tool_snap
                        .filter(|s| {
                            !shift
                                && matches!(
                                    s.kind,
                                    snaps::SnapKind::OnEdge
                                        | snaps::SnapKind::Guide
                                        | snaps::SnapKind::Midpoint
                                )
                        })
                        .and_then(|s| state.snaps.get(&view)?.2.edge_at(s.p))
                        .map(|(a, b)| (a.truncate(), b.truncate()));
                }
                plan_tool(doc, level, tool, p, state, selection)
            }
            (PaneKind::Axonometric | PaneKind::Schedule, _) => Ok(()),
        };
        if let Err(e) = result {
            error = Some(e.to_string());
        }
    }

    // what the pane under the pointer does is said in the status bar,
    // never over the drawing
    if style.decorations && ui.rect_contains_pointer(rect) {
        state.hint = Some(
            match (kind, tool) {
                (PaneKind::Plan { .. }, Tool::Select) => {
                    "Click to select, Shift+click to add, drag on empty paper for a box. Drag grips to stretch; Enter or a double-click opens Edit mode to add and remove corners. M move, G grab, R rotate, S scale, Shift+D duplicate."
                }
                (PaneKind::Plan { .. }, t) => t.hint(),
                (PaneKind::Section { .. }, t) => t.section_hint(),
                (PaneKind::Axonometric, Tool::Tag) => Tool::Tag.hint(),
                (PaneKind::Axonometric, Tool::Note) => Tool::Note.hint(),
                (PaneKind::Axonometric, Tool::Align) => {
                    "Align in 3D: click a face, edge, corner, centre line or grid line for the reference (empty space takes the plane of the level nearest the ground), then a face to align, stretch or extend to it. Tab picks what is behind. Esc lets go."
                }
                (PaneKind::Axonometric, _) => {
                    "Drag to orbit, click to select. The Tag tool works here too. Right-drag pans, the wheel zooms."
                }
                (PaneKind::Schedule, _) => {
                    "Click a row to select its element."
                }
            },
        );
    }
    error
}

/// Underlays (another level traced under a plan) are drawn in this colour.
pub const UNDERLAY_COLOR: Color32 = Color32::from_rgb(178, 184, 196);

/// Drag a level's line or head in a section or elevation: the level (and
/// everything on it) follows the pointer up and down, onto model points it
/// snaps to, else to the nearest centimetre (half inch). Returns `None`
/// when the pointer isn't dragging a level.
#[allow(clippy::too_many_arguments)]
fn drag_level(
    doc: &mut Document,
    plan: &Drawing,
    xf: &Xf,
    response: &egui::Response,
    state: &mut PlanState,
    selection: &mut Selection,
    mm: f64,
    snapped: Option<snaps::Snap>,
) -> Option<Option<String>> {
    if response.drag_started_by(egui::PointerButton::Primary) {
        let press = response.ctx.input(|i| i.pointer.press_origin())?;
        // the grip on a selected level's head moves the head instead
        let on_head = plan.items.iter().any(|it| match it {
            PlanItem::Annotation { id, item } => {
                selection.contains(*id)
                    && matches!(item.shape, creabim_geom::annotation::Shape::Level { at, .. } if xf.to_screen(at).distance(press) < 9.0)
            }
            _ => false,
        });
        if on_head {
            return None;
        }
        let w = xf.to_world(press);
        let id = hit_test(&plan.items, w, 6.0 / xf.scale as f64, mm)?;
        let l = doc.model().level(id)?;
        state.level_drag = Some((id, l.elevation - w.y));
        state.drag_owner = Some(response.id);
        selection.only(id);
    }
    if state.level_drag.is_some() && state.drag_owner != Some(response.id) {
        return None;
    }
    let (id, off) = state.level_drag?;
    if response.drag_stopped() || !response.dragged() {
        state.level_drag = None;
        return Some(None);
    }
    let p = response.interact_pointer_pos()?;
    let step = if crate::units::get().is_imperial() {
        0.0127
    } else {
        0.01
    };
    let z = match snapped {
        Some(s) => s.p.y,
        None => ((xf.to_world(p).y + off) / step).round() * step,
    };
    let name = doc
        .model()
        .get(id)
        .map(|e| e.name.clone())
        .unwrap_or_default();
    let r = doc.edit_merged(id, "Move level", |e| {
        if let ElementKind::Level(l) = &mut e.kind {
            l.elevation = z;
        }
    });
    state.status = Some(format!(
        "{name} at {}. Everything on it moves with it.",
        crate::units::elevation(z)
    ));
    Some(r.err().map(|e| e.to_string()))
}

/// Guides are drawn in this colour, in every pane.
/// Split's cutting line and plane (MU39).
pub const SPLIT_RED: Color32 = Color32::from_rgb(222, 60, 60);

pub const GUIDE_COLOR: Color32 = Color32::from_rgb(190, 60, 170);

/// The part of the screen segment ab inside `r`.
pub fn clip_to_rect(a: Pos2, b: Pos2, r: Rect) -> Option<(Pos2, Pos2)> {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    let d = b - a;
    for (p, q) in [
        (-d.x, a.x - r.min.x),
        (d.x, r.max.x - a.x),
        (-d.y, a.y - r.min.y),
        (d.y, r.max.y - a.y),
    ] {
        if p.abs() < 1e-9 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
    }
    (t0 < t1).then(|| (a + d * t0, a + d * t1))
}

/// The temporary dimensions while drawing in this pane (George
/// 2026-12-07): the dimensions, whether a typed value was entered, and
/// the point a click places (moved to the typed value). Only in a plan,
/// under the pointer, with a tool that places something, and not while
/// temporary dimensions are turned off.
#[allow(clippy::too_many_arguments)]
fn draw_dims_here(
    ui: &egui::Ui,
    doc: &Document,
    kind: PaneKind,
    tool: Tool,
    view: ElementId,
    hover_world: Option<DVec2>,
    detail_last: Option<DVec2>,
    response: &egui::Response,
    state: &mut PlanState,
) -> (Vec<crate::drawdims::DrawDim>, bool, Option<DVec2>) {
    use crate::drawdims;
    if state.draw_dims.tool != Some(tool) {
        state.draw_dims.clear();
        state.draw_dims.tool = Some(tool);
    }
    let (PaneKind::Plan { level }, Some(h), true) = (kind, hover_world, response.hovered()) else {
        return (vec![], false, hover_world);
    };
    let _ = view;
    if !drawdims::shows(tool) || state.temp_dims_off || state.modal.is_some() {
        state.draw_dims.shown = false;
        state.draw_dims.clear();
        return (vec![], false, hover_world);
    }
    let _p = crate::app::Perf::new("plan: draw dims");
    let model = doc.model();
    let lines = drawdims::lines(model, level, state.temp_ref);
    let outline_last = state
        .outline
        .as_ref()
        .filter(|o| o.level == level)
        .and_then(|o| o.points.last().copied());
    let from = state.pending.or(detail_last).or(outline_last);
    // typed only for a point a click places on its own: a line's next
    // point has the tracker, an outline tool's digits pick its mode
    let typable = from.is_none() && !tool.draws_outline() && state.outline.is_none();
    if !typable {
        state.draw_dims.clear();
    }
    let along = drawdims::along_host(tool);
    let host_dir = state.host_pick.and_then(|id| match &model.get(id)?.kind {
        ElementKind::Wall(w) if w.length() > 1e-9 => Some(w.direction()),
        _ => None,
    });
    let fr = match (along, host_dir) {
        (true, Some(d)) => (d, d.perp()),
        (true, None) => {
            state.draw_dims.shown = false;
            return (vec![], false, hover_world);
        }
        _ => drawdims::frame(from, h),
    };
    // a line being drawn: not back along itself to where it started
    let back = from.map(|a| (a - h).normalize_or_zero());
    let sides: Vec<usize> = (0..if along { 2 } else { 4 })
        .filter(|s| {
            let d = [fr.0, -fr.0, fr.1, -fr.1][*s];
            back.is_none_or(|b| d.dot(b) < 0.7)
        })
        .collect();
    let sides = &sides[..];
    // what a click would place, round its point: kept while a value is
    // typed (the ghost is then shown at the moved point)
    let extent = if state.draw_dims.typing() {
        state.draw_dims.extent
    } else if crate::ghost::shows(tool) && from.is_none() {
        crate::ghost::cached(model, level, tool, h, state).and_then(|g| {
            drawdims::extent_of(
                g.parts
                    .iter()
                    .flat_map(|p| p.points.iter().map(|q| q.truncate())),
                h,
                fr,
            )
        })
    } else {
        None
    };
    state.draw_dims.extent = extent;
    let extent = extent.unwrap_or([0.0; 4]);
    let mut dims = drawdims::measure(&lines, h, fr, extent, sides);
    for _ in 0..std::mem::take(&mut state.draw_dims.tabs) {
        state.draw_dims.next_side(&dims);
    }
    let enter = typable && state.draw_dims.keys(ui.ctx(), &dims);
    let moved = state.draw_dims.moved(h, &dims);
    if moved.distance(h) > 1e-9 {
        // shown at the typed value: the typed side is what was typed
        let keep = state.draw_dims.side;
        dims = drawdims::measure(&lines, moved, fr, extent, sides);
        state.draw_dims.side = keep.or(state.draw_dims.side);
    }
    state.draw_dims.shown = !dims.is_empty();
    (dims, enter, Some(moved))
}

/// A click with a drawing tool in a plan (or on a level in the 3D view).
/// The points of a chain of clicks (walls, beams) are kept for alignment
/// tracking while it goes on.
pub fn plan_tool(
    doc: &mut Document,
    level: ElementId,
    tool: Tool,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), creabim_core::ModelError> {
    let started = state.pending.is_none();
    let r = plan_click(doc, level, tool, p, state, selection);
    match state.pending {
        Some(q) => {
            if started || state.chain.0 != Some(level) {
                state.chain = (Some(level), vec![]);
            }
            if state.chain.1.last() != Some(&q) {
                state.chain.1.push(q);
            }
        }
        None => state.chain.1.clear(),
    }
    r
}

/// A wall as the Wall tool draws it between two clicks: along its location
/// line, the exterior to the right of the direction drawn unless flipped.
pub fn new_wall(
    model: &creabim_core::Model,
    level: ElementId,
    state: &PlanState,
    a: DVec2,
    b: DVec2,
) -> Wall {
    let height = model.level(level).map_or(3.0, |l| l.height);
    let mut w = Wall::new(level, a, b, state.wall_thickness, height);
    w.location = state.wall_location;
    // the wall type in use sets its thickness, location line and grid
    let typed = state.typed(model, Element::new("Wall", ElementKind::Wall(w.clone())));
    if let ElementKind::Wall(tw) = typed.kind {
        w = tw;
    }
    w.flip = state.wall_flip;
    // its base and top as the bar says (George 2026-11-24)
    state.members.place.wall(&mut w);
    creabim_core::walls::set_location_line(model, &mut w, a, b);
    w
}

/// `pts` moved `d` to its left, corner by corner (a ghost's faces).
pub fn offset_line(pts: &[DVec2], d: f64) -> Vec<DVec2> {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let before = (i > 0).then(|| (pts[i] - pts[i - 1]).normalize_or_zero());
            let after = (i + 1 < n).then(|| (pts[i + 1] - pts[i]).normalize_or_zero());
            let dir = match (before, after) {
                (Some(a), Some(b)) => (a + b).normalize_or(b),
                (Some(a), None) => a,
                (None, Some(b)) => b,
                _ => DVec2::X,
            };
            pts[i] + dir.perp() * d
        })
        .collect()
}

/// The faces of the wall being drawn from `a` to `b`, and where its
/// exterior is, for the preview.
pub fn wall_preview(
    model: &creabim_core::Model,
    state: &PlanState,
    a: DVec2,
    b: DVec2,
) -> Option<[(DVec2, DVec2); 3]> {
    if a.distance(b) < 1e-6 {
        return None;
    }
    let w = new_wall(model, ElementId::new(), state, a, b);
    let n = w.direction().perp() * (w.thickness / 2.0);
    let out = if w.flip { n } else { -n };
    let mid = (w.start + w.end) / 2.0;
    Some([
        (w.start + n, w.end + n),
        (w.start - n, w.end - n),
        // a tick from the middle out of the exterior face
        (mid + out, mid + out * 2.5),
    ])
}

fn plan_click(
    doc: &mut Document,
    level: ElementId,
    tool: Tool,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), creabim_core::ModelError> {
    // hard landscape is drawn and shown on the site plan alone (George
    // 2026-12-03), and so are the plot's fences
    if matches!(
        tool,
        Tool::Paving | Tool::Existing | Tool::Fence | Tool::Gate
    ) && state.in_view.is_some_and(|v| {
        matches!(doc.model().get(v).map(|e| &e.kind),
                Some(ElementKind::View(w)) if matches!(w.kind, creabim_core::ViewKind::Plan { .. })
                    && !w.graphics.range.is_site())
    }) {
        state.status = Some(match tool {
            Tool::Paving => "Hard landscape is drawn on the site plan.".into(),
            Tool::Existing => "Existing buildings are outlined on the site plan.".into(),
            _ => "Fences and gates are drawn on the site plan.".into(),
        });
        return Ok(());
    }
    match tool {
        Tool::Select | Tool::Align | Tool::Trim | Tool::Measure => Ok(()),
        Tool::Level => {
            state.status = Some(
                "Level lines are drawn in a section or elevation. Here, add, rename and move levels in the Levels window.".into(),
            );
            state.want_levels = true;
            Ok(())
        }
        Tool::Section | Tool::Elevation => match state.pending.take() {
            None => {
                state.pending = Some(p);
                Ok(())
            }
            Some(a) if a.distance(p) > 0.2 => {
                let sta = structural_view(doc, state.in_view);
                add_section_view(doc, a, p, tool == Tool::Section, sta, selection)
            }
            Some(_) => Ok(()),
        },
        Tool::Wall => crate::drawways::wall_click(doc, level, p, state, selection),
        Tool::Door | Tool::Window | Tool::Opening | Tool::Niche => {
            place_opening(doc, level, p, tool, state, selection)
        }
        Tool::Dimension
        | Tool::Tag
        | Tool::Angle
        | Tool::Radius
        | Tool::Diameter
        | Tool::ArcLength
        | Tool::Note
        | Tool::PipeSizes
        | Tool::Text
        | Tool::SpotLevel
        | Tool::EdgeLevel
        | Tool::Sketch
        | Tool::Callout
        | Tool::Detail
        | Tool::Line
        | Tool::Polyline
        | Tool::Arc
        | Tool::Curve
        | Tool::Circle
        | Tool::Point
        | Tool::Fill
        | Tool::Slope => Ok(()),
        // a library profile placed at the click, pulled up (MU36)
        Tool::Extrusion if state.parts.extrusion_library.is_some() => {
            let name = state.parts.extrusion_library.clone().unwrap_or_default();
            let Some(outline) = creabim_core::profiles::find(doc.model(), &name) else {
                state.status = Some(format!("There is no profile {name} any more."));
                return Ok(());
            };
            let s = &state.parts;
            let mut part = creabim_core::parts::Part::extrusion(
                level,
                outline.iter().map(|q| *q + p).collect(),
                s.extrusion_base,
                s.extrusion_height,
            );
            part.profile = Some(name.clone());
            let e = Element::new(name.clone(), ElementKind::Part(part));
            let id = e.id;
            doc.commit(creabim_core::Transaction::new("Place profile").insert(e))?;
            selection.only(id);
            state.status = Some(format!(
                "{name} placed, pulled up {}. Click again for another.",
                crate::units::len(s.extrusion_height)
            ));
            Ok(())
        }
        Tool::Slab
        | Tool::Roof
        | Tool::Shaft
        | Tool::Extrusion
        | Tool::Void
        | Tool::Terrain
        | Tool::Paving
        | Tool::Existing
        | Tool::Mass
        | Tool::Room
        | Tool::Ceiling
        | Tool::UfhZone => crate::slabtool::click(doc, level, p, state, selection),
        Tool::Sweep | Tool::Planting | Tool::Chimney => {
            crate::partstool::click(doc, level, tool, p, state, selection)
        }
        Tool::Column
        | Tool::Beam
        | Tool::Stair
        | Tool::Lift
        | Tool::Escalator
        | Tool::Ramp
        | Tool::RetainingWall
        | Tool::Fence
        | Tool::Gate
        | Tool::Railing
        | Tool::Footing
        | Tool::Gutter
        | Tool::Downpipe
        | Tool::Soffit
        | Tool::RoofWindow
        | Tool::Rooflight
        | Tool::SunTunnel
        | Tool::Dormer
        | Tool::Capping
        | Tool::ChimneyFlashing
        | Tool::RoofOutlet => crate::memberstool::click(doc, level, tool, p, state, selection),
        Tool::Pipe => crate::pipesui::click(doc, level, p, state, selection),
        Tool::Object => crate::objecttool::click(doc, level, p, state, selection),
        Tool::RoomSeparator => crate::roomtool::separator_click(doc, level, p, state, selection),
        Tool::Tiling => crate::roomtool::tiling_click(doc, level, p, state, selection),
        Tool::Guide => match state.pending.take() {
            None => {
                state.pending = Some(p);
                Ok(())
            }
            Some(a) => {
                let (ga, gb) = match state.guide_edge.take() {
                    Some((e0, e1)) => (p, p + (e1 - e0)),
                    None if a.distance(p) > 0.01 => (a, p),
                    None => return Ok(()),
                };
                let z = doc.model().level(level).map_or(0.0, |l| l.elevation);
                let e = Element::new(
                    "Guide",
                    ElementKind::Guide(creabim_core::Guide {
                        level: Some(level),
                        a: ga.extend(z),
                        b: gb.extend(z),
                    }),
                );
                doc.commit(Transaction::new("Add guide").insert(e))
            }
        },
        Tool::Grid => match state.pending.take() {
            None => {
                state.pending = Some(p);
                Ok(())
            }
            Some(a) if a.distance(p) > 0.1 => {
                let e = creabim_core::grids::new_grid(doc.model(), state.grid_group, a, p);
                state.status = Some(format!("Added {}. Click again for the next line.", e.name));
                selection.only(e.id);
                doc.commit(Transaction::new("Add grid line").insert(e))
            }
            Some(a) => {
                state.pending = Some(a);
                Ok(())
            }
        },
    }
}

/// The centre lines of what plan or section `view` draws, seen edge on
/// (see `crate::centres`), kept until the model changes.
fn pane_centre_lines(
    state: &mut PlanState,
    doc: &Document,
    view: ElementId,
    kind: PaneKind,
    plan: &Drawing,
) -> Arc<Vec<crate::aligntool::CentreLine>> {
    let rev = doc.model().revision();
    if let Some((r, lines)) = state.centre_lines.get(&view) {
        if *r == rev {
            return lines.clone();
        }
    }
    let (space, look) = match kind {
        PaneKind::Plan { .. } => (Space::Plan, -DVec3::Z),
        PaneKind::Section { start, end } => (
            Space::Section { start, end },
            (end - start).normalize_or_zero().perp().extend(0.0),
        ),
        _ => return Arc::new(vec![]),
    };
    let drawn: HashSet<ElementId> = plan.items.iter().map(|i| i.id()).collect();
    let (scene, current) = cached_pick_scene(state, doc, view);
    let to_pane = |p: DVec3| model_to_pane(space, p);
    let lines: Vec<crate::aligntool::CentreLine> =
        crate::centres::all(doc.model(), &scene, &|id| drawn.contains(&id))
            .iter()
            .filter_map(|c| {
                let (a, b) = crate::centres::edge_on(c, look, &to_pane)?;
                Some((c.id, a, b))
            })
            .collect();
    let lines = Arc::new(lines);
    if current {
        state.centre_lines.insert(view, (rev, lines.clone()));
    }
    lines
}

/// A 3D view's frame and the snaps of what it shows, kept until the model
/// changes.
fn axo_frame_snaps(
    state: &mut PlanState,
    doc: &Document,
    view: ElementId,
) -> Option<Arc<(creabim_geom::section::AxoFrame, Snapper)>> {
    let rev = doc.model().revision();
    if let Some((r, fs)) = state.axo_snaps.get(&view) {
        if *r == rev {
            return Some(fs.clone());
        }
    }
    let Some(ElementKind::View(View {
        kind: ViewKind::Axonometric { azimuth, altitude },
        hidden,
        ..
    })) = doc.model().get(view).map(|e| &e.kind)
    else {
        return None;
    };
    let frame = creabim_geom::section::AxoFrame::new(doc.model(), *azimuth, *altitude);
    let hidden = hidden.hidden_set(doc.model());
    let (scene, current) = cached_pick_scene(state, doc, view);
    let mut snapper = Snapper::from_scene(&scene, &[]);
    snapper.add_grids(doc.model(), &hidden);
    let fs = Arc::new((frame, snapper));
    if current {
        state.axo_snaps.insert(view, (rev, fs.clone()));
    }
    Some(fs)
}

/// What the Align tool takes under pointer `p` of 3D view `view`: the
/// face of what the pre-selection reads there (Tab may have moved it), an
/// object snap, and the lowest level for empty space.
fn axo_align_under(
    state: &mut PlanState,
    doc: &Document,
    view: ElementId,
    fs: &(creabim_geom::section::AxoFrame, Snapper),
    xf: &Xf,
    p: Pos2,
    cfg: &snaps::SnapSettings,
) -> crate::align3d::Under {
    let model = doc.model();
    // the level nearest the ground
    let level = model
        .levels()
        .map(|(e, l)| (e.id, l.elevation))
        .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
    let (scene, _) = cached_pick_scene(state, doc, view);
    let (frame, snapper) = (&fs.0, &fs.1);
    let (o, d) = frame.ray(xf.to_world(p));
    let chosen = state.hover.as_ref().and_then(|h| h.at(Pane::View(view), p));
    let face = crate::align3d::face_pick(model, &scene, o, d, chosen);
    let project = |m: DVec3| Some(xf.to_screen(frame.project(m).truncate()));
    let free = face.as_ref().map(|f| f.face.point);
    let snap = snapper
        .snap(cfg, p, &project, None, free)
        .filter(|s| s.kind != SnapKind::Grid);
    let edge = snap.and_then(|s| snapper.edge_at(s.p));
    let (centres, centre) =
        crate::align3d::centres_under(model, &scene, face.as_ref(), p, &project);
    let centre = centre.filter(|_| crate::align3d::takes_centres(&state.align));
    crate::align3d::Under {
        face,
        snap,
        edge,
        level,
        centres,
        centre,
    }
}

/// The element a section or 3D view shows at drawing point `p`, found by
/// casting the viewing ray through the model.
fn ray_pick(doc: &Document, view: ElementId, kind: PaneKind, p: DVec2) -> Option<ElementId> {
    let scene = pick_scene(doc.model(), view);
    ray_pick_all(doc.model(), &scene, view, kind, p, None)
        .first()
        .copied()
}

/// The model view `view` picks from: what it leaves out is not in it.
fn pick_scene(model: &creabim_core::Model, view: ElementId) -> Arc<Vec<SceneItem>> {
    // what the view leaves out can't be clicked in it, and isn't in the
    // model its drawing was made from
    let (hidden, axo) = match model.get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => (
            creabim_core::visibility::ViewHidden::left_out(model, v),
            matches!(v.kind, creabim_core::ViewKind::Axonometric { .. }),
        ),
        _ => Default::default(),
    };
    let without = creabim_core::visibility::without(model, &hidden);
    // the scene the 3D view and the sections are drawn from, built once
    let scene = creabim_geom::shared_scene(&without);
    if hidden.is_empty() && !axo {
        return scene;
    }
    let mut scene: Vec<SceneItem> = scene
        .iter()
        .filter(|s| !hidden.contains(&s.id))
        .cloned()
        .collect();
    // a 3D view's crop boxes cut its drawing, and what they cut away
    // can't be clicked either
    if axo {
        let boxes = creabim_geom::cropbox::active(model, Some(view));
        creabim_geom::cropbox::crop_scene(model, &mut scene, &boxes);
    }
    Arc::new(scene)
}

/// [`pick_scene`], kept until the model changes. After a change a worker
/// makes the next one, and the last one picks meanwhile: the pointer over
/// a drawing never waits for the whole model (George 2026-12-30). Also
/// whether it is of the model as it stands.
fn cached_pick_scene(
    state: &mut PlanState,
    doc: &Document,
    view: ElementId,
) -> (Arc<Vec<SceneItem>>, bool) {
    let workers = state.workers.clone();
    let model = doc.model();
    let slot = state.pick_scenes.entry(view).or_default();
    let scene = slot
        .get(workers.as_ref(), model.revision(), || {
            let model = model.clone();
            move || pick_scene(&model, view)
        })
        .cloned()
        .unwrap_or_default();
    (scene, slot.of() == Some(model.revision()))
}

/// Every element the viewing ray through drawing point `p` passes, nearest
/// first. In a plan the ray looks down through the level, and only what
/// the plan draws (`drawn`) counts.
fn ray_pick_all(
    model: &creabim_core::Model,
    scene: &[SceneItem],
    view: ElementId,
    kind: PaneKind,
    p: DVec2,
    drawn: Option<&HashSet<ElementId>>,
) -> Vec<ElementId> {
    let (o, d) = match kind {
        PaneKind::Plan { level } => {
            // a click inside a floor picks its slab
            let slabs: Vec<(ElementId, Vec<DVec2>)> = model
                .iter()
                .filter_map(|e| match &e.kind {
                    ElementKind::Slab(s) if s.level == level => Some((e.id, s.outline())),
                    _ => None,
                })
                .collect();
            let slab = slab_at(&slabs, p);
            let Some(drawn) = drawn else {
                return slab.into_iter().collect();
            };
            let z = model.level(level).map_or(0.0, |l| l.elevation);
            let o = DVec3::new(p.x, p.y, z + 100.0);
            let mut out: Vec<ElementId> =
                creabim_geom::pick::pick_all(scene, o.as_vec3(), -glam::Vec3::Z)
                    .into_iter()
                    .filter(|h| drawn.contains(&h.id) && o.z - h.t as f64 > z - 1.0)
                    .map(|h| h.id)
                    .collect();
            if let Some(s) = slab.filter(|s| !out.contains(s)) {
                out.push(s);
            }
            return out;
        }
        PaneKind::Schedule => return vec![],
        PaneKind::Section { start, end } => {
            let look = (end - start).normalize_or_zero().perp();
            let xy = PaneKind::section_point(start, end, p);
            (DVec3::new(xy.x, xy.y, p.y), look.extend(0.0))
        }
        PaneKind::Axonometric => {
            let Some(ElementKind::View(View {
                kind: ViewKind::Axonometric { azimuth, altitude },
                ..
            })) = model.get(view).map(|e| &e.kind)
            else {
                return vec![];
            };
            creabim_geom::section::AxoFrame::new(model, *azimuth, *altitude).ray(p)
        }
    };
    creabim_geom::pick::pick_all(scene, o.as_vec3(), d.as_vec3())
        .into_iter()
        .map(|h| h.id)
        .collect()
}

/// What holds others and turns see-through in X-ray: walls, slabs,
/// roofs and masses.
pub fn is_xray_host(kind: &ElementKind) -> bool {
    match kind {
        ElementKind::Wall(_) | ElementKind::Slab(_) | ElementKind::Roof(_) => true,
        ElementKind::FreeMesh(m) => !matches!(
            m.ifc_class.as_str(),
            "IfcBeam" | "IfcColumn" | "IfcMember" | "IfcStair" | "IfcRailing"
        ),
        _ => false,
    }
}

/// With X-ray on, what is inside comes before what holds it: the beam in
/// the wall is what a click takes first.
pub fn xray_order(model: &creabim_core::Model, under: &mut [ElementId]) {
    under.sort_by_key(|id| model.get(*id).is_some_and(|e| is_xray_host(&e.kind)));
}

/// Everything under drawing point `p` of a view, in the order a click
/// takes it: its linework first, then what the view ray passes.
#[allow(clippy::too_many_arguments)]
fn under_pointer(
    state: &mut PlanState,
    doc: &Document,
    view: ElementId,
    kind: PaneKind,
    plan: &Drawing,
    p: DVec2,
    tol: f64,
    mm: f64,
) -> Vec<ElementId> {
    let mut under = hit_all(&plan.items, p, tol, mm);
    // a crop box's dashed outline picks it (A4-5)
    for (id, lo, hi) in crop_rects(doc.model(), view) {
        let c = [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)];
        if (0..4).any(|i| segment_distance(p, c[i], c[(i + 1) % 4]) < tol) && !under.contains(&id) {
            under.push(id);
        }
    }
    // a reference's outline picks it (MU19), after what is drawn
    for (id, r) in creabim_core::reference::in_view(doc.model(), view) {
        if r.hidden || under.contains(&id) {
            continue;
        }
        if let Some(c) = r.outline() {
            if (0..4).any(|i| segment_distance(p, c[i], c[(i + 1) % 4]) < tol) {
                under.push(id);
                continue;
            }
        }
    }
    let (scene, _) = cached_pick_scene(state, doc, view);
    let drawn: HashSet<ElementId> = match kind {
        PaneKind::Plan { .. } => plan.items.iter().map(|i| i.id()).collect(),
        _ => HashSet::new(),
    };
    for id in ray_pick_all(doc.model(), &scene, view, kind, p, Some(&drawn)) {
        // the scene may be of a moment ago
        if !under.contains(&id) && doc.model().get(id).is_some() {
            under.push(id);
        }
    }
    // clouds last: their points are everywhere, what is drawn goes first
    let mut clouds = vec![];
    // a cloud a section cuts, by any of its points it shows
    for (id, r) in crate::trace::clouds_in_section(doc.model(), view) {
        if r.locked || clouds.contains(&id) {
            continue;
        }
        if let Some(slice) = state.ref_cache.section(doc.model(), id, r, view) {
            if slice.nearest(p, tol).is_some() {
                clouds.push(id);
            }
        }
    }
    for (id, r) in creabim_core::reference::in_view(doc.model(), view) {
        if r.hidden || clouds.contains(&id) {
            continue;
        }
        // a drawing (a DXF, a map's cadastre) by any of its lines, after
        // what is drawn in the model
        if !r.locked && !matches!(r.source, creabim_core::RefSource::Points { .. }) {
            if let Some(ix) = state.ref_cache.index(doc.model(), id, r) {
                if ix.touches(p, tol) {
                    clouds.push(id);
                }
            }
            continue;
        }
        // a cloud is picked by any of its points the plan shows
        if matches!(r.source, creabim_core::RefSource::Points { .. }) && !r.locked {
            if let Some(slice) = state.ref_cache.slice(doc.model(), id, r, view) {
                let own = r.unplace(p);
                if slice.nearest(own, tol / r.scale.max(1e-9)).is_some() {
                    clouds.push(id);
                }
            }
        }
    }
    for id in clouds {
        if !under.contains(&id) {
            under.push(id);
        }
    }
    // underlays and guides drawn from elsewhere are not picked here
    under.retain(|id| doc.model().get(*id).is_some());
    if state.xray.contains(&view) {
        xray_order(doc.model(), &mut under);
    }
    under
}

/// A click with a drawing tool in a section or elevation. `p` is the
/// drawing point (along the line, height); `picked` is what is under it.
#[allow(clippy::too_many_arguments)]
fn section_tool(
    doc: &mut Document,
    start: DVec2,
    end: DVec2,
    tool: Tool,
    p: DVec2,
    picked: Option<ElementId>,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), creabim_core::ModelError> {
    let at = |p: DVec2| PaneKind::section_point(start, end, p);
    match tool {
        Tool::Level => match state.pending.take() {
            None => {
                state.pending = Some(p);
                state.status = Some(format!(
                    "New level at {}. Click where its line ends.",
                    crate::units::elevation(p.y)
                ));
                Ok(())
            }
            Some(a) => {
                let model = doc.model();
                let z = a.y;
                if model.levels().any(|(_, l)| (l.elevation - z).abs() < 1e-4) {
                    state.status = Some("There is a level at that height already.".into());
                    return Ok(());
                }
                // up to the next level, or as tall as the one below
                let list = creabim_core::levels::sorted(model);
                let height = list
                    .iter()
                    .find(|(_, _, l)| l.elevation > z + 1e-6)
                    .map(|(_, _, l)| l.elevation - z)
                    .or_else(|| {
                        list.iter()
                            .rev()
                            .find(|(_, _, l)| l.elevation < z)
                            .map(|(_, _, l)| l.height)
                    })
                    .unwrap_or(3.0)
                    .max(0.5);
                let name = creabim_core::levels::storey_name(model, z);
                let (mut tx, id, _) = creabim_core::levels::add(model, &name, z, height, true);
                tx.label = "Draw level".into();
                selection.only(id);
                state.status = Some(format!(
                    "Added {name} at {} with its floor plan. Drag its line to move it.",
                    crate::units::elevation(z)
                ));
                doc.commit(tx)
            }
        },
        Tool::Wall => match state.pending.take() {
            None => {
                state.pending = Some(p);
                Ok(())
            }
            Some(a) => {
                let (x0, x1) = (a.x.min(p.x), a.x.max(p.x));
                let (z0, z1) = (a.y.min(p.y), a.y.max(p.y));
                if x1 - x0 < 0.05 {
                    return Ok(());
                }
                let Some((level, elevation)) = level_below(doc, z0) else {
                    return Ok(());
                };
                let height = if z1 - z0 < 0.1 {
                    doc.model().level(level).map_or(3.0, |l| l.height)
                } else {
                    z1 - z0
                };
                // set just behind the section plane, so its face is what you drew
                let behind =
                    (end - start).normalize_or_zero().perp() * (state.wall_thickness / 2.0 + 0.01);
                let e = Element::new(
                    "Wall",
                    ElementKind::Wall(Wall {
                        level,
                        start: at(DVec2::new(x0, 0.0)) + behind,
                        end: at(DVec2::new(x1, 0.0)) + behind,
                        thickness: state.wall_thickness,
                        height,
                        base_offset: z0 - elevation,
                        material: None,
                        assembly: None,
                        flip: false,
                        location: Default::default(),
                        top: Default::default(),
                        disallow_join: [false; 2],
                        attach_top: vec![],
                        attach_base: vec![],
                        curtain: None,
                        layer_ends: vec![],
                        bulge: 0.0,
                        bearing: None,
                        fire_partial: false,
                        fire_partial_off: false,
                        no_fire_barriers: false,
                        shape: None,
                        plinth_steps: Vec::new(),
                    }),
                );
                // its type's thickness, but its drawn height
                let mut e = state.typed(doc.model(), e);
                if let ElementKind::Wall(w) = &mut e.kind {
                    w.height = height;
                }
                selection.only(e.id);
                doc.commit(Transaction::new("Draw wall in section").insert(e))
            }
        },
        Tool::Door | Tool::Window | Tool::Opening | Tool::Niche => {
            // the wall under the cursor hosts the opening (or the wall of
            // the door or window under it)
            let Some(mut host) = picked else {
                return Ok(());
            };
            if let Some(ElementKind::Opening(o)) = doc.model().get(host).map(|e| &e.kind) {
                host = o.host;
            }
            let Some(ElementKind::Wall(w)) = doc.model().get(host).map(|e| e.kind.clone()) else {
                return Ok(());
            };
            let look = (end - start).normalize_or_zero().perp();
            let d = w.direction();
            if d.perp_dot(look).abs() < 1e-6 {
                return Ok(()); // seen edge-on
            }
            // where the viewing ray through the click meets the wall's centreline
            let o = at(p);
            let t = (w.start - o).perp_dot(d) / look.perp_dot(d);
            let u = (o + look * t - w.start).dot(d);
            let base = doc.model().level(w.level).map_or(0.0, |l| l.elevation) + w.base_offset;
            let (kind, name) = match tool {
                Tool::Door => (OpeningKind::Door, "Door"),
                Tool::Opening => (OpeningKind::Hole, "Penetration"),
                Tool::Niche => (OpeningKind::Niche, "Niche"),
                _ => (OpeningKind::Window, "Window"),
            };
            let mut e = state.typed(
                doc.model(),
                Element::new(
                    name,
                    ElementKind::Opening(Opening {
                        niche_depth: None,
                        head: None,
                        garage: None,
                        host,
                        kind,
                        offset: 0.0,
                        sill: 0.0,
                        width: if kind == OpeningKind::Door { 0.9 } else { 1.2 },
                        height: match kind {
                            OpeningKind::Door => 2.1,
                            OpeningKind::Window => 1.3,
                            OpeningKind::Hole => 1.0,
                            OpeningKind::Niche => state.members.niche[1],
                        },
                        material: None,
                        frame: Default::default(),
                        flip_hand: false,
                        flip_facing: false,
                        no_outer_sill: false,
                        no_inner_sill: false,
                        threshold: false,
                        threshold_material: None,
                        penetration: None,
                        setback: None,
                        reveal: None,
                        division: None,
                        door: None,
                        texts: None,
                        performance: if kind == OpeningKind::Window {
                            creabim_core::joinery::default_window_performance()
                        } else {
                            None
                        },
                    }),
                ),
            );
            let ElementKind::Opening(op) = &mut e.kind else {
                return Ok(());
            };
            if let Some(k) = state.members.garage.filter(|_| kind == OpeningKind::Door) {
                op.garage = Some(creabim_core::garage::GarageDoor::new(k));
                let [w, h, _] = state.members.garage_size;
                (op.width, op.height) = (w, h);
            }
            if let Some(k) =
                (state.members.head).filter(|_| kind != OpeningKind::Niche && !op.is_garage())
            {
                op.head = Some(creabim_core::headshape::Head::new(k));
            }
            if kind == OpeningKind::Niche {
                // into the face seen, as wide and deep as the bar says
                op.width = state.members.niche[0];
                op.niche_depth = Some(state.members.niche_depth);
                let n = DVec2::new(-d.y, d.x);
                op.flip_facing = false;
                if op.faces_left(&w) != (n.dot(look) < 0.0) {
                    op.flip_facing = true;
                }
            }
            if op.width > w.length() {
                return Ok(());
            }
            // where it was clicked: along the wall, and up it but for doors
            op.offset = (u - op.width / 2.0).clamp(0.0, w.length() - op.width);
            if kind != OpeningKind::Door {
                op.sill =
                    (p.y - base - op.height / 2.0).clamp(0.0, (w.height - op.height).max(0.0));
            } else {
                // a door stands on the storey's floor, not a sunk wall's base
                op.sill = -w.base_offset;
            }
            selection.only(e.id);
            doc.commit(
                Transaction::new(format!("Place {} in section", name.to_lowercase())).insert(e),
            )
        }
        Tool::Mass => {
            let Some((level, elevation)) = level_below(doc, p.y) else {
                return Ok(());
            };
            let xy = at(p);
            let e = Element::new(
                "Mass",
                ElementKind::FreeMesh(FreeMesh::new(
                    Some(level),
                    DVec3::new(xy.x, xy.y, p.y - elevation),
                    EditMesh::cuboid(DVec3::new(2.0, 2.0, 3.0)),
                )),
            );
            selection.only(e.id);
            doc.commit(Transaction::new("Add mass").insert(e))
        }
        Tool::Slab => match state.pending.take() {
            None => {
                state.pending = Some(p);
                Ok(())
            }
            Some(a) => {
                let (x0, x1) = (a.x.min(p.x), a.x.max(p.x));
                if x1 - x0 < 0.1 {
                    return Ok(());
                }
                // the top snaps to the nearest level; the drawn height is the thickness
                let top = a.y.max(p.y);
                let Some((level, _)) = doc
                    .model()
                    .levels()
                    .map(|(e, l)| (e.id, l.elevation))
                    .min_by(|x, y| (x.1 - top).abs().total_cmp(&(y.1 - top).abs()))
                else {
                    return Ok(());
                };
                let dy = (a.y - p.y).abs();
                let thickness = if dy > 0.05 { dy } else { 0.25 };
                let (d0, d1) = depth_of_walls(doc, level, start, end, x0, x1);
                let look = (end - start).normalize_or_zero().perp();
                let corner = |x: f64, d: f64| at(DVec2::new(x, 0.0)) + look * d;
                let mut boundary = vec![
                    corner(x0, d0),
                    corner(x1, d0),
                    corner(x1, d1),
                    corner(x0, d1),
                ];
                if signed_area(&boundary) < 0.0 {
                    boundary.reverse();
                }
                let e = Element::new(
                    "Slab",
                    ElementKind::Slab(Slab {
                        layer_edges: vec![],
                        reinforcement: None,
                        slope: None,
                        kind: None,
                        level,
                        boundary,
                        thickness,
                        material: None,
                        top_offset: 0.0,
                        bulges: vec![],
                        assembly: None,
                        holes: vec![],
                    }),
                );
                // the slab type in use, unless its thickness was drawn
                let e = if dy > 0.05 {
                    e
                } else {
                    state.typed(doc.model(), e)
                };
                selection.only(e.id);
                doc.commit(Transaction::new("Draw slab in section").insert(e))
            }
        },
        Tool::Guide => match state.pending.take() {
            None => {
                state.pending = Some(p);
                Ok(())
            }
            Some(a) if a.distance(p) > 0.01 => {
                let e = Element::new(
                    "Guide",
                    ElementKind::Guide(creabim_core::Guide {
                        level: None,
                        a: at(a).extend(a.y),
                        b: at(p).extend(p.y),
                    }),
                );
                doc.commit(Transaction::new("Add guide").insert(e))
            }
            Some(_) => Ok(()),
        },
        // a steel or timber member (a bracing rod up a wall) from one
        // point of the frame seen to another (George 2026-12-08)
        Tool::Beam => match state.members.framing.clone() {
            Some(f) => framing_in_section(doc, start, end, &f, p, picked, state, selection),
            None => {
                state.status = Some(
                    "In a section or elevation only steel and timber members are drawn (Statika tab).".into(),
                );
                Ok(())
            }
        },
        Tool::Section | Tool::Elevation => match state.pending.take() {
            None => {
                state.pending = Some(p);
                Ok(())
            }
            Some(a) if (p.x - a.x).abs() > 0.05 => {
                // a new view square to this one, through the first click,
                // looking towards the side of the second
                let look = (end - start).normalize_or_zero().perp();
                let base = at(DVec2::new(a.x, 0.0));
                let (near, far) = model_depth(doc, start, end);
                let (s, e) = if p.x > a.x {
                    (base + look * far, base + look * near)
                } else {
                    (base + look * near, base + look * far)
                };
                let sta = structural_view(doc, state.in_view);
                add_section_view(doc, s, e, tool == Tool::Section, sta, selection)
            }
            Some(_) => Ok(()),
        },
        _ => Ok(()),
    }
}

fn signed_area(p: &[DVec2]) -> f64 {
    (0..p.len())
        .map(|i| p[i].perp_dot(p[(i + 1) % p.len()]))
        .sum::<f64>()
        / 2.0
}

/// How far back from a section line the walls of `level` reach, within the
/// drawing range `x0..x1`: (nearest, furthest). A slab drawn in a section
/// runs back this far.
fn depth_of_walls(
    doc: &Document,
    level: ElementId,
    start: DVec2,
    end: DVec2,
    x0: f64,
    x1: f64,
) -> (f64, f64) {
    let along = (end - start).normalize_or_zero();
    let look = along.perp();
    let mut range: Option<(f64, f64)> = None;
    for e in doc.model().iter() {
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        if w.level != level {
            continue;
        }
        let pts = [w.start, w.end].map(|q| ((q - start).dot(along), (q - start).dot(look)));
        let (u0, u1) = (pts[0].0.min(pts[1].0), pts[0].0.max(pts[1].0));
        if u1 < x0 - 0.5 || u0 > x1 + 0.5 {
            continue;
        }
        for (_, d) in pts {
            range = Some(range.map_or((d, d), |(lo, hi)| (lo.min(d), hi.max(d))));
        }
    }
    match range {
        Some((lo, hi)) if hi - lo > 0.1 => (lo, hi),
        _ => (0.0, 5.0),
    }
}

/// The range of the model in front of a section line, with room to spare:
/// how long a section drawn across it should be.
fn model_depth(doc: &Document, start: DVec2, end: DVec2) -> (f64, f64) {
    let look = (end - start).normalize_or_zero().perp();
    let scene = (*creabim_geom::shared_scene(doc.model())).clone();
    let (lo, hi) = scene
        .iter()
        .flat_map(|s| s.mesh.positions.iter())
        .map(|p| (DVec2::new(p[0] as f64, p[1] as f64) - start).dot(look))
        .fold((f64::MAX, f64::MIN), |(a, b), d| (a.min(d), b.max(d)));
    if lo > hi {
        (-2.0, 10.0)
    } else {
        (lo - 2.0, hi + 2.0)
    }
}

/// Is `view` one of the structural drawings?
/// What the view a section is drawn in is for: a new section is drawn as
/// it is (a structural one, a trade's over the blind building, George
/// 2026-11-27).
fn structural_view(
    doc: &Document,
    view: Option<ElementId>,
) -> Option<creabim_core::viewmodes::Purpose> {
    match view.and_then(|v| doc.model().get(v)).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => Some(creabim_core::viewmodes::Purpose::of(v)),
        _ => None,
    }
}

/// How deep behind the section plane (`start` → `end`, looking to its
/// left side's perpendicular) the member `id` lies where the drawing's
/// x is `x`: a column at its centre, a beam at its axis there.
fn member_depth(
    model: &creabim_core::Model,
    id: ElementId,
    start: DVec2,
    end: DVec2,
    x: f64,
) -> Option<(f64, bool)> {
    let dir = (end - start).normalize_or_zero();
    let look = dir.perp();
    let depth = |p: DVec2| (p - start).dot(look);
    match &model.get(id)?.kind {
        ElementKind::Column(c) => Some((depth(c.position), true)),
        ElementKind::Beam(b) => {
            let (ua, ub) = ((b.start - start).dot(dir), (b.end - start).dot(dir));
            // seen end-on: its near end, unsure
            if (ub - ua).abs() < 0.2 * b.length().max(1e-6) {
                return Some((depth(b.start).min(depth(b.end)), false));
            }
            let t = ((x - ua) / (ub - ua)).clamp(0.0, 1.0);
            Some((depth(b.start + (b.end - b.start) * t), true))
        }
        _ => None,
    }
}

/// The frame's node nearest `q` as the view sees it: the ends of the
/// members' axes and where two axes cross, about as deep as `q`; `q`
/// itself when none is within 0,2 m. A rod drawn to a post's foot or a
/// ring beam's corner so meets the axes exactly.
fn frame_node(model: &creabim_core::Model, start: DVec2, end: DVec2, q: DVec3) -> DVec3 {
    let dir = (end - start).normalize_or_zero();
    let look = dir.perp();
    let axes: Vec<(DVec3, DVec3)> = model
        .iter()
        .filter(|e| creabim_core::framing::of(e).is_some())
        .filter_map(|e| creabim_core::framing::axis(model, e))
        .collect();
    let mut nodes: Vec<DVec3> = axes.iter().flat_map(|(a, b)| [*a, *b]).collect();
    for (i, (a, b)) in axes.iter().enumerate() {
        for (c, d) in &axes[i + 1..] {
            // the closest points of the two axes
            let (u, v) = (*b - *a, *d - *c);
            let w = *a - *c;
            let (uu, uv, vv) = (u.dot(u), u.dot(v), v.dot(v));
            let den = uu * vv - uv * uv;
            if den < 1e-12 {
                continue;
            }
            let s = ((uv * v.dot(w) - vv * u.dot(w)) / den).clamp(0.0, 1.0);
            let t = ((uu * v.dot(w) - uv * u.dot(w)) / den).clamp(0.0, 1.0);
            let (p1, p2) = (*a + u * s, *c + v * t);
            if p1.distance(p2) < 0.02 {
                nodes.push((p1 + p2) / 2.0);
            }
        }
    }
    let seen = |p: DVec3| DVec2::new((p.truncate() - start).dot(dir), p.z);
    let depth = |p: DVec3| (p.truncate() - start).dot(look);
    nodes
        .into_iter()
        .filter(|n| (depth(*n) - depth(q)).abs() < 0.25)
        .map(|n| (seen(n).distance(seen(q)), n))
        .filter(|(d, _)| *d < 0.2)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(q, |(_, n)| n)
}

/// A framing member drawn in a section or elevation: two clicks on the
/// members seen (a post's foot, a ring beam's corner…). The depth comes
/// from the member clicked; the second point keeps the first one's
/// depth when it hits nothing, and the other way round.
#[allow(clippy::too_many_arguments)]
fn framing_in_section(
    doc: &mut Document,
    start: DVec2,
    end: DVec2,
    f: &creabim_core::framing::Framing,
    p: DVec2,
    picked: Option<ElementId>,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), creabim_core::ModelError> {
    let depth = picked.and_then(|id| member_depth(doc.model(), id, start, end, p.x));
    let Some(a) = state.pending.take() else {
        state.pending = Some(p);
        state.pending_depth_sure = depth.is_some_and(|d| d.1);
        state.pending_depth = depth.map(|d| d.0);
        state.status = Some(match depth {
            Some(_) => "Click the member's other end.".into(),
            None => "Click the other end on a column or beam: its depth is taken from it.".into(),
        });
        return Ok(());
    };
    let first = state
        .pending_depth
        .take()
        .map(|d| (d, state.pending_depth_sure));
    if a.distance(p) < 0.05 {
        return Ok(());
    }
    // a sure depth (a column, a beam seen along) wins over an end-on
    // beam's near end
    let sure = |d: Option<(f64, bool)>| d.filter(|d| d.1).map(|d| d.0);
    let any = |d: Option<(f64, bool)>| d.map(|d| d.0);
    let d0 = sure(first).or(sure(depth)).or(any(first)).or(any(depth));
    let d1 = sure(depth).or(sure(first)).or(any(depth)).or(any(first));
    let (Some(d0), Some(d1)) = (d0, d1) else {
        state.status = Some(
            "Click on a column or beam seen in the view: the member's depth is taken from it."
                .into(),
        );
        return Ok(());
    };
    let dir = (end - start).normalize_or_zero();
    let look = dir.perp();
    let at = |q: DVec2, d: f64| (start + dir * q.x + look * d).extend(q.y);
    let (pa, pb) = (
        frame_node(doc.model(), start, end, at(a, d0)),
        frame_node(doc.model(), start, end, at(p, d1)),
    );
    let Some((level, _)) = crate::sketch::level_below(doc, pa.z.min(pb.z)) else {
        return Ok(());
    };
    let mut b = creabim_core::Beam::new(level, pa.truncate(), pb.truncate());
    crate::app::framingui::make_beam(&mut b, f, 0.0);
    if pa.truncate().distance(pb.truncate()) < 1e-3 {
        state.status = Some("A member straight up is drawn as a column.".into());
        return Ok(());
    }
    // the axis through both points: its top line half a section above
    // them, square to it
    b.rise = [0.0, pb.z - pa.z];
    b.up = crate::app::framingui::up_of(&b);
    let lift = b.up.unwrap_or(DVec3::Z) * (b.depth / 2.0);
    let (ta, tb) = (pa + lift, pb + lift);
    b.start = ta.truncate();
    b.end = tb.truncate();
    b.top_offset = 0.0;
    let top = b.top(doc.model());
    b.top_offset = top - ta.z;
    b.rise = [0.0, tb.z - ta.z];
    let name = crate::app::framingui::name_of(f);
    let e = state.typed(doc.model(), Element::new(name, ElementKind::Beam(b)));
    state.status = Some("Member added. Click its next start, or Esc.".into());
    crate::memberstool::add_tagged(
        doc,
        selection,
        e,
        Transaction::new("Draw member in section"),
    )
}

/// Add a section or elevation view along `a` → `b`, named in sequence;
/// drawn in a structural drawing, one of them (its mark shown only in
/// their plans, George 2026-11-23).
fn add_section_view(
    doc: &mut Document,
    a: DVec2,
    b: DVec2,
    cut: bool,
    purpose: Option<creabim_core::viewmodes::Purpose>,
    selection: &mut Selection,
) -> Result<(), creabim_core::ModelError> {
    use creabim_core::viewmodes::Purpose;
    let structural = purpose == Some(Purpose::Structural);
    let n = doc
        .model()
        .iter()
        .filter(|e| matches!(&e.kind, ElementKind::View(v) if matches!(v.kind, ViewKind::Section { cut: c, .. } if c == cut)))
        .count();
    let name = if cut {
        format!("Section {}", section_letter(n))
    } else {
        format!("Elevation {}", n + 1)
    };
    let mut v = View::section(a, b, 30.0, cut);
    if let Some(p) = purpose.filter(|p| *p != Purpose::Architecture) {
        p.apply(&mut v);
    }
    let e = Element::new(name.clone(), ElementKind::View(v));
    selection.only(e.id);
    doc.commit(Transaction::new(format!("Add {name}")).insert(e))?;
    // a structural one with its P/V marks and spot levels (George
    // 2026-11-24)
    if structural {
        if let Some(tx) = creabim_geom::structural::section_marks(doc.model()) {
            doc.commit(tx)?;
        }
    }
    Ok(())
}

/// Preview of a section or elevation being placed in a section: a vertical
/// line at the first click with an arrow to the side it will look.
fn preview_cross_section(painter: &egui::Painter, xf: &Xf, a: DVec2, b: DVec2, accent: Color32) {
    let (lo, hi) = xf.world_bounds();
    let stroke = Stroke::new(1.5, accent);
    painter.line_segment(
        [
            xf.to_screen(DVec2::new(a.x, lo.y)),
            xf.to_screen(DVec2::new(a.x, hi.y)),
        ],
        stroke,
    );
    let side = if b.x > a.x { 1.0 } else { -1.0 };
    let tip = xf.to_screen(DVec2::new(a.x, b.y)) + Vec2::new(side * 24.0, 0.0);
    let root = xf.to_screen(DVec2::new(a.x, b.y));
    painter.arrow(root, tip - root, stroke);
}

/// From a pane's drawing point to the model: plans are level at `z`;
/// sections stand on their line.
fn pane_to_model(space: Space, w: DVec2, z: f64) -> DVec3 {
    match space {
        Space::Section { start, end } => {
            (start + (end - start).normalize_or_zero() * w.x).extend(w.y)
        }
        Space::Plan | Space::Model => w.extend(z),
    }
}

/// A part's size while Divide is open: small, on a paper chip.
/// None is drawn over one already in `taken`: zoomed out, sizes thin out
/// rather than pile up.
pub fn divide_label(
    painter: &egui::Painter,
    at: Pos2,
    text: &str,
    ink: Color32,
    taken: &mut Vec<egui::Rect>,
) {
    let font = egui::FontId::proportional(11.0);
    let g = painter.layout_no_wrap(text.to_string(), font, ink);
    let r = egui::Rect::from_center_size(at, g.size() + egui::vec2(8.0, 4.0));
    if taken.iter().any(|t| t.expand(2.0).intersects(r)) {
        return;
    }
    taken.push(r);
    painter.rect(
        r,
        4.0,
        Color32::from_black_alpha(170),
        Stroke::new(1.0, ink.gamma_multiply(0.6)),
        egui::StrokeKind::Middle,
    );
    painter.galley(r.min + egui::vec2(4.0, 2.0), g, ink);
}

fn model_to_pane(space: Space, p: DVec3) -> DVec2 {
    match space {
        Space::Section { start, end } => DVec2::new(
            (p.truncate() - start).dot((end - start).normalize_or_zero()),
            p.z,
        ),
        Space::Plan | Space::Model => p.truncate(),
    }
}

/// The Move and Rotate tools, and G, R and S (move, rotate and scale) and
/// Shift+D (copy) while the pointer is over this pane. Returns `Some` while
/// one runs here. `pick` finds the element under the pointer, for
/// Shift+click while the base point is picked.
#[allow(clippy::too_many_arguments)]
fn keyboard_edits(
    ui: &egui::Ui,
    doc: &mut Document,
    view: ElementId,
    space: Space,
    painter: &egui::Painter,
    response: &egui::Response,
    state: &mut PlanState,
    selection: &mut Selection,
    map: &PaneMap,
    pick: &dyn Fn(Pos2) -> Option<ElementId>,
) -> Option<Option<String>> {
    let shift = ui.input(|i| i.modifiers.shift);
    // the area that runs this view's move: the one that took it, else the
    // one under the pointer takes it now
    let mine = |m: &Modal| {
        m.pane == Some(view)
            && match m.owner {
                Some(o) => o == response.id,
                None => response.hovered(),
            }
    };
    // a tool's move still waiting for its base point follows the pointer
    // into another area (MU29: crossing a view on the way left it stuck
    // there): it is put back and armed again for this one
    let follows = state.modal.as_ref().is_some_and(|m| {
        m.flow == Flow::Tool && m.stage() == Stage::Base && response.hovered() && !mine(m)
    });
    if follows {
        if let Some(mut old) = state.modal.take() {
            let again = (old.mode, old.duplicated);
            old.discard(doc);
            state.armed = Some(again);
        }
    }
    if let Some(m) = state.modal.as_mut().filter(|m| mine(m)) {
        m.owner = Some(response.id);
        // Shift+click while the base point is picked adds or takes away
        if m.stage() == Stage::Base && shift && response.clicked() {
            if let Some(id) = response.interact_pointer_pos().and_then(pick) {
                selection.toggle(id);
                let grab = response.hover_pos().unwrap_or_default();
                state.status = Some(restart_modal(
                    doc,
                    &mut state.modal,
                    &selection.all(),
                    grab,
                    state.pivot,
                    state.cursor,
                ));
            }
            return Some(None);
        }
        m.panel(ui.ctx(), response.rect);
        let click = response.clicked();
        let right = response.secondary_clicked() && !shift;
        match m.update(
            doc,
            ui.ctx(),
            painter,
            response.hover_pos(),
            click,
            right,
            map,
        ) {
            Outcome::Running(s) => state.status = Some(s),
            Outcome::Done(s) | Outcome::Cancelled(s) => {
                state.status = Some(s);
                state.modal = None;
            }
        }
        if let Some(m) = &state.modal {
            state.move_target = m.works_on;
        }
        return Some(None);
    }
    if state.modal.is_some() || !response.hovered() || ui.ctx().egui_wants_keyboard_input() {
        return None;
    }
    selection.active?;
    let keys = start_keys(ui.ctx());
    let flow = if keys.is_some() {
        Flow::Keys
    } else {
        Flow::Tool
    };
    let mode = keys.or(state.armed)?;
    // Shift+D on views copies them at once, as the Duplicate button does
    if mode == (Mode::Move, true) {
        if let Some(r) = modal::duplicate_views(doc, &selection.all()) {
            state.armed = None;
            state.status = Some(match r {
                Ok(copies) => {
                    let said = modal::views_duplicated(doc, &copies);
                    selection.extend(copies, false);
                    said
                }
                Err(e) => e,
            });
            return Some(None);
        }
    }
    if keys.is_none() && only_paper(doc, &selection.all()) {
        return None;
    }
    // Scale on one underlay: by two points, the base point staying
    // (George, 2026-11-29)
    if mode == (Mode::Scale, false) {
        if let [one] = selection.all().as_slice() {
            if let Some(e) = doc.model().get(*one) {
                if let ElementKind::Reference(r) = &e.kind {
                    state.armed = None;
                    state.status = Some(if r.locked || e.locked {
                        "The underlay is locked: unlock it first.".into()
                    } else {
                        state.calibrate = Some((*one, vec![]));
                        SCALE_START.into()
                    });
                    return Some(None);
                }
            }
        }
    }
    let grab = response.hover_pos()?;
    state.armed = None;
    let extras = (state.armed_grip.take(), std::mem::take(&mut state.in_place));
    state.cancel();
    let ids = selection.all();
    match start_modal(
        doc,
        mode,
        &ids,
        None,
        space,
        Some(view),
        grab,
        state.pivot,
        state.cursor,
        flow,
        state.move_target,
        None,
    )
    .and_then(|(m, copies)| Ok((with_extras(doc, m, extras)?, copies)))
    {
        Ok((m, copies)) => {
            if copies != ids {
                selection.extend(copies, false);
            }
            state.status = Some(start_hint(&m));
            state.modal = Some(m);
        }
        Err(e) => state.status = Some(e),
    }
    Some(None)
}

/// Is everything selected written on a sheet (notes, marks)? Then only a
/// sheet runs its Move: a plan or the 3D view the pointer crosses on the
/// way must not take it (MU30).
pub fn only_paper(doc: &Document, ids: &[ElementId]) -> bool {
    let model = doc.model();
    let sheet = |v: ElementId| matches!(model.get(v).map(|e| &e.kind), Some(ElementKind::Sheet(_)));
    !ids.is_empty()
        && ids.iter().all(|id| match model.get(*id).map(|e| &e.kind) {
            Some(ElementKind::PaperMark(_)) => true,
            Some(ElementKind::Note(n)) => sheet(n.view),
            _ => false,
        })
}

/// What the edge palette asked of an armed edit: the grip [`Mode::Grip`]
/// drives, and whether an offset changes the original.
pub fn with_extras(
    doc: &mut Document,
    mut m: Modal,
    (grip, in_place): (Option<crate::handles::HandleKind>, bool),
) -> Result<Modal, String> {
    if let Some(k) = grip {
        m = m.with_grip(doc, k)?;
    }
    if in_place {
        m.set_copy(doc, false);
    }
    Ok(m)
}

/// What to do first, as a running edit begins.
pub fn start_hint(m: &Modal) -> String {
    if m.duplicated && m.mode == Mode::Move {
        return match m.stage() {
            Stage::Base => "Copy made: click a base point, then where it goes. Typed distances work; Esc or a right-click takes the copy away.".into(),
            _ => "Copy made: move the pointer and click where it goes. Esc or a right-click takes the copy away.".into(),
        };
    }
    match (m.stage(), m.mode) {
        (Stage::Base, Mode::Rotate) => "Rotate: click the centre to turn about.".into(),
        (Stage::Base, _) => {
            "Move: click the base point, the point you move by. It snaps; Shift+click adds or takes away elements.".into()
        }
        (_, mode) => format!(
            "{mode:?}: move the pointer, or type a value. X, Y or Z keeps to an axis."
        ),
    }
}

/// Start the running Move or Rotate tool again on a new selection, as it
/// was changed with Shift+click before the base point. Returns a message.
pub fn restart_modal(
    doc: &mut Document,
    modal: &mut Option<Modal>,
    ids: &[ElementId],
    grab: Pos2,
    pivot: modal::Pivot,
    cursor: Option<DVec3>,
) -> String {
    let Some(old) = modal.take() else {
        return String::new();
    };
    let mut old = old;
    old.undo_edit(doc);
    if ids.is_empty() {
        return "Nothing selected: click what to move.".into();
    }
    match Modal::start(
        doc,
        old.mode,
        ids,
        None,
        old.space,
        old.pane,
        grab,
        pivot,
        cursor,
        old.plane(),
    ) {
        Ok(m) => {
            let n = ids.len();
            *modal = Some(m.with_flow(Flow::Tool).with_works_on(old.works_on));
            format!(
                "{n} selected. Shift+click adds or takes away more; click the base point to go on."
            )
        }
        Err(e) => e,
    }
}

/// The first step of Scale by two points, as told in the status.
pub const SCALE_START: &str = "Scale by two points: click the base point on the underlay, the point that stays where it is (Alt: no snapping).";

/// Which keyboard edit the keys pressed this frame start, if any:
/// (mode, duplicate first).
pub fn start_keys(ctx: &egui::Context) -> Option<(Mode, bool)> {
    let sketching = crate::sketch::sketching(ctx);
    ctx.input(|i| {
        if i.modifiers.command || i.modifiers.alt {
            return None;
        }
        let shift = i.modifiers.shift;
        if shift && i.key_pressed(egui::Key::D) {
            Some((Mode::Move, true))
        } else if shift {
            None
        } else if i.key_pressed(egui::Key::G) {
            Some((Mode::Move, false))
        } else if i.key_pressed(egui::Key::R) && !sketching {
            Some((Mode::Rotate, false))
        } else if i.key_pressed(egui::Key::S) {
            Some((Mode::Scale, false))
        } else {
            None
        }
    })
}

/// Start a keyboard edit on the selection, copying it first for Shift+D.
/// Returns the edit and the elements it works on (the copies, if made).
#[allow(clippy::too_many_arguments)]
pub fn start_modal(
    doc: &mut Document,
    (mode, duplicate): (Mode, bool),
    ids: &[ElementId],
    face: Option<usize>,
    space: Space,
    pane: Option<ElementId>,
    grab: Pos2,
    pivot: modal::Pivot,
    cursor: Option<DVec3>,
    flow: Flow,
    works_on: modal::Target,
    plane: Option<creabim_core::Workplane>,
) -> Result<(Modal, Vec<ElementId>), String> {
    // Mirror copy previews its copies as Ctrl does, so Ctrl can still
    // turn it back into a plain mirror
    let mirror_copy = duplicate && mode == Mode::Mirror;
    let duplicate = duplicate && !mirror_copy;
    let targets = if duplicate {
        modal::duplicate(doc, ids)?
    } else {
        ids.to_vec()
    };
    // a selected mass face is what G moves; the Move tool picks its face
    // itself when it works on faces
    let face = face.filter(|_| !duplicate && flow == Flow::Keys);
    match Modal::start(
        doc, mode, &targets, face, space, pane, grab, pivot, cursor, plane,
    ) {
        Ok(mut m) => {
            m.duplicated = duplicate;
            if mirror_copy {
                m.set_copy(doc, true);
            }
            // a mass's picked vertices in Edit mode are what moves (MU39)
            if let ([one], false) = (targets.as_slice(), duplicate) {
                if let Some(vs) = crate::handles::mesh_pick(*one) {
                    m.set_verts(doc, *one, vs);
                }
            }
            Ok((m.with_flow(flow).with_works_on(works_on), targets))
        }
        Err(e) => {
            if duplicate {
                doc.discard_last();
            }
            Err(e)
        }
    }
}

/// Drawing a sketch in a plan or section. Returns `Some` when it used the
/// frame's input.
#[allow(clippy::too_many_arguments)]
fn sketch_tool(
    ui: &egui::Ui,
    doc: &mut Document,
    view: ElementId,
    space: Space,
    xf: &Xf,
    painter: &egui::Painter,
    response: &egui::Response,
    state: &mut PlanState,
    selection: &mut Selection,
    hover: Option<DVec3>,
    shift: bool,
    exact: bool,
) -> Option<Option<String>> {
    let project = |p: DVec3| Some(xf.to_screen(model_to_pane(space, p)));
    // a sketch being drawn in another pane is left alone
    let mine = state.sketch.as_ref().is_some_and(|d| d.pane == Some(view));
    let draft = state.sketch.as_mut().filter(|d| d.pane == Some(view));
    if let Some(hint) = crate::sketch::shape_controls(ui, response.rect, Some(view), draft) {
        state.status = Some(hint);
    }
    let tol = 10.0 / xf.scale as f64;
    let on_plane = match (&state.sketch, hover) {
        (Some(d), Some(m)) if mine => Some(d.snap(d.plane.to_plane(m), tol, shift, !exact)),
        _ => None,
    };
    if let (Some(d), true) = (&state.sketch, mine) {
        d.draw(painter, &project, on_plane);
    }
    if !mine && !response.clicked() {
        return None;
    }
    let (enter, escape) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    let finish = |doc: &mut Document, state: &mut PlanState, selection: &mut Selection, closed| {
        let d = state.sketch.take()?;
        match d.finish(doc, closed) {
            Ok(Some(id)) => {
                selection.only(id);
                state.status = Some(
                    "Sketch added. Press E to extrude it into a mass, or G to move it.".into(),
                );
                Some(None)
            }
            Ok(None) => Some(None),
            Err(e) => Some(Some(e.to_string())),
        }
    };
    if escape && state.sketch.is_some() {
        state.sketch = None;
        return Some(None);
    }
    if enter || (response.secondary_clicked() && state.sketch.is_some()) {
        return finish(doc, state, selection, false);
    }
    if !response.clicked() {
        return None;
    }
    let m = hover?;
    if !mine {
        state.sketch = None;
    }
    match &mut state.sketch {
        None => {
            let plane = match space {
                Space::Section { start, end } => Workplane {
                    origin: m,
                    x: (end - start).normalize_or_zero().extend(0.0),
                    y: DVec3::Z,
                },
                Space::Plan | Space::Model => Workplane {
                    origin: m,
                    ..Workplane::ground(m.z)
                },
            };
            let draft = SketchDraft::new(plane, Some(view));
            let shape = crate::sketch::shape(ui.ctx());
            state.status = Some(crate::sketch::hint(shape, Some(&draft)));
            state.sketch = Some(draft);
            Some(None)
        }
        Some(d) => match d.click(on_plane?) {
            Some(Click::Closed) => finish(doc, state, selection, true),
            // a site plan symbol: its point, then the way it faces
            Some(Click::Added)
                if (crate::sketch::mark().is_some() || crate::sketch::turning().is_some())
                    && d.points.len() >= 2 =>
            {
                finish(doc, state, selection, false)
            }
            Some(Click::Added) => {
                state.status = Some(if crate::sketch::turning().is_some() {
                    crate::i18n::tr("Now click along the road, the way into the turning area.")
                } else if crate::sketch::mark().is_some() {
                    crate::i18n::tr("Now click the way it faces (an entrance: where it leads).")
                } else {
                    crate::sketch::hint(d.shape, Some(d))
                });
                Some(None)
            }
            None => Some(None),
        },
    }
}

/// The element and the walls whose ends meet it: what a drag on it may
/// change, so it must not snap to itself.
pub fn joined_with(doc: &Document, id: ElementId) -> Vec<ElementId> {
    let mut out = vec![id];
    if let Some(ElementKind::Wall(w)) = doc.model().get(id).map(|e| &e.kind) {
        for e in doc.model().iter() {
            if let ElementKind::Wall(o) = &e.kind {
                let touch = [o.start, o.end]
                    .iter()
                    .any(|p| p.distance(w.start) < 1e-3 || p.distance(w.end) < 1e-3);
                if touch && e.id != id {
                    out.push(e.id);
                }
            }
        }
    }
    out
}

/// The line nearest `at` within `tol` in plan `view`: one drawn, or one
/// of the drawings shown in it or in the plan traced under it (a map's
/// parcel boundary, a DXF's line). Its ends give its direction.
pub fn line_at(
    state: &mut PlanState,
    model: &creabim_core::Model,
    view: ElementId,
    plan: &Drawing,
    at: DVec2,
    tol: f64,
) -> Option<(DVec2, DVec2)> {
    let mut best: Option<(f64, DVec2, DVec2)> = None;
    let mut consider = |a: DVec2, b: DVec2| {
        let d = segment_distance(at, a, b);
        if a.distance(b) > 1e-6 && d < tol && best.is_none_or(|(bd, ..)| d < bd) {
            best = Some((d, a, b));
        }
    };
    for it in &plan.items {
        match it {
            PlanItem::Line { a, b, .. } => consider(*a, *b),
            PlanItem::Polygon { points, .. } => {
                for k in 0..points.len() {
                    consider(points[k], points[(k + 1) % points.len()]);
                }
            }
            _ => {}
        }
    }
    let shown_in: Vec<ElementId> = std::iter::once(view)
        .chain(underlay_view(model, view))
        .collect();
    for v in shown_in {
        for (id, r) in creabim_core::reference::in_view(model, v) {
            if r.hidden {
                continue;
            }
            if let Some(ix) = state.ref_cache.index(model, id, r) {
                for [a, b] in ix.near(at, tol, usize::MAX).0 {
                    consider(a, b);
                }
            }
        }
    }
    best.map(|(_, a, b)| (a, b))
}

/// The plan view drawn under plan `view` (its underlay), if any.
pub fn underlay_view(model: &creabim_core::Model, view: ElementId) -> Option<ElementId> {
    match model.get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => v.underlay.view(model, view),
        _ => None,
    }
}

/// What another profession drew, seen in this plan's underlay (another
/// plan under it): shown faintly, but its pipes, ducts, cables and
/// devices are no snap, a pipe is never caught on another profession's
/// (George 2026-12-09). Its building and plant stay snaps; all the
/// trades' and the coordination plans keep every trade's.
fn foreign_underlay(
    model: &creabim_core::Model,
    view: ElementId,
    items: &[PlanItem],
) -> Vec<ElementId> {
    use creabim_core::viewmodes::{belongs_id, Belongs, DisplayMode};
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return vec![];
    };
    let all_trades =
        DisplayMode::of(v) == DisplayMode::Services && (v.coordination || v.trade.is_none());
    if all_trades {
        return vec![];
    }
    let mut out: Vec<ElementId> = items
        .iter()
        .filter(|it| {
            matches!(
                it,
                PlanItem::Line {
                    pen: creabim_geom::plan::Pen::Underlay,
                    ..
                } | PlanItem::Arc {
                    pen: creabim_geom::plan::Pen::Underlay,
                    ..
                }
            )
        })
        .map(|it| it.id())
        .filter(|id| matches!(belongs_id(model, *id), Belongs::Trade(t) if Some(t) != v.trade))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Rebuild a view's snaps when the model changed, but not during a drag,
/// which changes the model every frame.
fn refresh_snaps(
    state: &mut PlanState,
    model: &creabim_core::Model,
    view: ElementId,
    plan: &Drawing,
    exclude: &[ElementId],
) {
    let revision = model.revision();
    let dragging = state.grip.is_some()
        || state
            .modal
            .as_ref()
            .is_some_and(|m| m.pane == Some(view) && m.freezes_snaps());
    // built once per model change with everything in it; what is left out
    // (the selection) is only hidden, so selecting builds nothing (MU39)
    // (nor from a drawing older than the model, while the new one is built)
    let fresh = state
        .snaps
        .get(&view)
        .is_some_and(|(r, _, _)| *r == revision || dragging || state.drawing_behind);
    let revision = if state.drawing_behind { 0 } else { revision };
    if !fresh {
        let _p = crate::app::Perf::new("plan snaps: build");
        // a valve's symbol is no snap: its strokes crowd the fixtures'
        // connections a pipe is drawn to (George 2026-12-04)
        let valves: Vec<ElementId> = model
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Valve(_)))
            .map(|e| e.id)
            .collect();
        let mut valves = valves;
        valves.extend(foreign_underlay(model, view, &plan.items));
        // a drafted point snaps at its middle only, not at its cross's
        // arms (George 2026-12-11)
        valves.extend(
            crate::snaps::detail_points(model, view)
                .into_iter()
                .map(|p| p.0),
        );
        let mut s = Snapper::from_drawing(&plan.items, &valves);
        s.add_detail_points(model, view);
        s.add_underlay_centres(model, view);
        s.add_column_centres(model, view);
        s.add_pipe_ends(model, view);
        s.add_connectors(model, view);
        s.add_downpipe_feet(model, view);
        add_reference_snaps(&mut s, state, model, view);
        if let Some(under) = underlay_view(model, view) {
            add_reference_snaps(&mut s, state, model, under);
        }
        state.snaps.insert(view, (revision, vec![], s));
    }
    if let Some((_, ex, s)) = state.snaps.get_mut(&view) {
        if ex != exclude {
            *ex = exclude.to_vec();
            s.hide(exclude);
        }
    }
}

/// The lines of the references shown in `view` (another view's linework,
/// a DXF drawing) snap as an underlay's do: ends, middles and along them
/// (MU32). A picture has no lines to snap to.
fn add_reference_snaps(
    s: &mut Snapper,
    state: &mut PlanState,
    model: &creabim_core::Model,
    view: ElementId,
) {
    // a cloud cut by a section, in the section's own coordinates
    let same = creabim_core::Reference::new(creabim_core::RefSource::View(view), vec![]);
    for (id, r) in crate::trace::clouds_in_section(model, view) {
        if let Some(slice) = state.ref_cache.section(model, id, r, view) {
            s.add_cloud(slice, &same, id);
        }
    }
    for e in model.iter() {
        let ElementKind::Reference(r) = &e.kind else {
            continue;
        };
        if r.hidden || !r.shown_in.contains(&view) {
            continue;
        }
        let shown = state.ref_cache.get(model, e.id, r);
        // a cloud's points, as the plan shows them
        if let crate::trace::Shown::Cloud(_) = shown {
            if let Some(slice) = state.ref_cache.slice(model, e.id, r, view) {
                s.add_cloud(slice, r, e.id);
            }
            continue;
        }
        // a drawing's lines and points, all of them, looked up near the
        // pointer (a map's cadastre ran past the 20 000 lines snapped to
        // before, and no other drawing in the plan snapped after it)
        if let Some(ix) = state.ref_cache.index(model, e.id, r) {
            s.add_drawing(ix, e.id);
        }
    }
}

/// The floor plans' ranges in a section (MU34 A1, MU36): a band per plan
/// from its view depth up to its cut, as wide as the section's range
/// (its own ends, dragged out or in, kept per section); the cut a solid
/// line, the depth dashed. One plan is read at a time: the one dragged,
/// selected or under the pointer shows its band, name and grips; the
/// others a faint cut line. A line is dragged up and down by its grip,
/// or clicked to type its height. Returns `Some` while dragging.
#[allow(clippy::too_many_arguments)]
fn plan_ranges(
    doc: &mut Document,
    painter: &egui::Painter,
    xf: &Xf,
    response: &egui::Response,
    state: &mut PlanState,
    selection: &Selection,
    grips: bool,
    section: ElementId,
    drawing: &Drawing,
) -> Option<Option<String>> {
    let model = doc.model();
    let mut seen = std::collections::HashSet::new();
    let mut ranges: Vec<(ElementId, f64, f64, f64, String)> = vec![];
    for e in model.iter() {
        let ElementKind::View(v) = &e.kind else {
            continue;
        };
        let ViewKind::Plan { level, cut_height } = v.kind else {
            continue;
        };
        if v.ceiling_plan || !seen.insert(level) {
            continue;
        }
        let Some(l) = model.level(level) else {
            continue;
        };
        let below = model
            .levels()
            .map(|(_, x)| x.elevation)
            .filter(|z| *z < l.elevation - 1e-6)
            .fold(None, |m: Option<f64>, z| Some(m.map_or(z, |m| m.max(z))));
        let depth = v.graphics.depth(l.elevation, below);
        ranges.push((
            e.id,
            l.elevation,
            l.elevation + cut_height,
            l.elevation - depth,
            e.name.clone(),
        ));
    }
    let accent = crate::theme::interaction();
    // the band's ends, in the drawing: its own, else the drawing's width
    let (ex0, ex1) = *state.range_ends.entry(section).or_insert_with(|| {
        drawing
            .bounds()
            .map_or((-5.0, 5.0), |(lo, hi)| (lo.x - 1.0, hi.x + 1.0))
    });
    let sx = |x: f64| xf.to_screen(DVec2::new(x, 0.0)).x;
    let y_of = |z: f64| xf.to_screen(DVec2::new(0.0, z)).y;
    let (x0, x1) = (sx(ex0), sx(ex1));
    let pointer = response.hover_pos();
    let dragged = state.range_drag.map(|d| d.0);
    let near_line = pointer
        .filter(|p| p.x >= x0 - 8.0 && p.x <= x1 + 8.0)
        .and_then(|p| {
            ranges
                .iter()
                .flat_map(|r| {
                    [
                        (r.0, (y_of(r.2) - p.y).abs()),
                        (r.0, (y_of(r.3) - p.y).abs() + 2.0),
                    ]
                })
                .filter(|(_, d)| *d < 8.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(id, _)| id)
        });
    // the last one read stays only while the pointer is inside its band
    // or by its end handles; else none is lit (MU36: quiet until asked)
    let kept = state.range_focus.filter(|f| {
        state.range_edit.is_some()
            || pointer.is_some_and(|p| {
                ranges.iter().find(|r| r.0 == *f).is_some_and(|r| {
                    let (a, b) = (y_of(r.2), y_of(r.3));
                    p.y >= a.min(b) - 10.0
                        && p.y <= a.max(b) + 10.0
                        && p.x >= x0 - 14.0
                        && p.x <= x1 + 14.0
                })
            })
    });
    let focus = dragged
        .or_else(|| ranges.iter().find(|r| selection.contains(r.0)).map(|r| r.0))
        .or(near_line)
        .or(kept);
    state.range_focus = focus;
    let mut over: Option<(ElementId, RangeGrip, f64)> = None;
    let mut order: Vec<&(ElementId, f64, f64, f64, String)> = ranges.iter().collect();
    order.sort_by_key(|r| Some(r.0) == focus);
    let font = egui::FontId::proportional(11.0);
    for (id, z, cut, deep, name) in order {
        let on = Some(*id) == focus;
        let (yc, yd) = (y_of(*cut), y_of(*deep));
        let ink = if on {
            accent
        } else {
            accent.gamma_multiply(0.45)
        };
        if on {
            let band = Rect::from_min_max(egui::pos2(x0, yc.min(yd)), egui::pos2(x1, yc.max(yd)));
            painter.rect_filled(band, 0.0, accent.gamma_multiply(0.12));
            painter.add(egui::Shape::dashed_line(
                &[egui::pos2(x0, yd), egui::pos2(x1, yd)],
                Stroke::new(1.2, accent),
                5.0,
                3.0,
            ));
            painter.text(
                egui::pos2(x1 - 6.0, yd + 3.0),
                egui::Align2::RIGHT_TOP,
                format!("view depth {}", crate::units::len(z - deep)),
                font.clone(),
                accent,
            );
            painter.text(
                egui::pos2(x1 - 6.0, yc - 3.0),
                egui::Align2::RIGHT_BOTTOM,
                format!("{name} · cut {}", crate::units::len(cut - z)),
                font.clone(),
                accent,
            );
        }
        painter.line_segment(
            [egui::pos2(x0, yc), egui::pos2(x1, yc)],
            Stroke::new(if on { 1.8 } else { 1.0 }, ink),
        );
        if !grips {
            continue;
        }
        let mut gs = vec![(yc, RangeGrip::Cut)];
        if on {
            gs.push((yd, RangeGrip::Depth));
        }
        for (y, g) in gs {
            let at = egui::pos2(x1, y);
            let hot = pointer.is_some_and(|p| p.distance(at) < 7.0);
            if on || hot {
                painter.circle(
                    at,
                    if hot { 5.5 } else { 4.5 },
                    Color32::WHITE,
                    Stroke::new(1.5, ink),
                );
            }
            if hot {
                over = Some((*id, g, *z));
            }
        }
    }
    // the band's own ends, dragged out or in like a section's
    if grips && focus.is_some() {
        let (ya, yb) = ranges
            .iter()
            .find(|r| Some(r.0) == focus)
            .map_or((0.0, 0.0), |r| (y_of(r.2), y_of(r.3)));
        let ym = (ya + yb) / 2.0;
        for (x, g) in [(x0, RangeGrip::Left), (x1, RangeGrip::Right)] {
            let at = egui::pos2(x, ym);
            let r = Rect::from_center_size(at, Vec2::new(7.0, 14.0));
            let hot = pointer.is_some_and(|p| r.expand(3.0).contains(p));
            painter.rect(
                r,
                2.0,
                if hot { accent } else { Color32::WHITE },
                Stroke::new(1.4, accent),
                egui::StrokeKind::Middle,
            );
            if hot {
                over = Some((focus.unwrap_or(section), g, 0.0));
            }
        }
    }
    if over.is_some() {
        painter.ctx().set_cursor_icon(match over.map(|o| o.1) {
            Some(RangeGrip::Left | RangeGrip::Right) => egui::CursorIcon::ResizeHorizontal,
            _ => egui::CursorIcon::ResizeVertical,
        });
    }
    // a click on a line: its height typed (MU36: precise values)
    // a cut line, or either grip; a depth line alone lies on the level
    // below's line, which a click there selects
    if response.clicked() && state.range_drag.is_none() {
        let hit = match over {
            Some((id, RangeGrip::Cut, _)) => Some((id, true)),
            Some((id, RangeGrip::Depth, _)) => Some((id, false)),
            _ => pointer.filter(|p| p.x >= x0 && p.x <= x1).and_then(|p| {
                ranges
                    .iter()
                    .find(|r| (y_of(r.2) - p.y).abs() < 5.0)
                    .map(|r| (r.0, true))
            }),
        };
        if let (Some((f, is_cut)), Some(p)) = (hit, pointer) {
            let z = ranges.iter().find(|r| r.0 == f).map_or(0.0, |r| r.1);
            state.range_edit = Some((f, is_cut, z, p));
            return Some(None);
        }
    }
    if let Some((id, is_cut, z, at)) = state.range_edit {
        let cur = ranges
            .iter()
            .find(|r| r.0 == id)
            .map(|r| if is_cut { r.2 - r.1 } else { r.1 - r.3 });
        let mut v = cur.unwrap_or(0.0);
        let mut close = false;
        egui::Area::new(egui::Id::new(("range.edit", section)))
            .order(egui::Order::Foreground)
            .fixed_pos(at + Vec2::new(12.0, -14.0))
            .show(painter.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(if is_cut { "Cut height" } else { "View depth" });
                        let r = ui.add(crate::units::drag(&mut v).range(0.0..=100.0));
                        r.request_focus();
                        if ui.input(|i| {
                            i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape)
                        }) {
                            close = true;
                        }
                    });
                });
            });
        if cur.is_some_and(|c| (c - v).abs() > 1e-9) {
            let r = doc.edit_merged(
                id,
                if is_cut {
                    "Plan cut height"
                } else {
                    "Plan view depth"
                },
                |e| {
                    if let ElementKind::View(view) = &mut e.kind {
                        if is_cut {
                            if let ViewKind::Plan { cut_height, .. } = &mut view.kind {
                                *cut_height = v.max(0.1);
                            }
                        } else {
                            view.graphics.range.view_depth = Some(v.max(0.0));
                        }
                    }
                },
            );
            let _ = z;
            if let Err(e) = r {
                return Some(Some(e.to_string()));
            }
        }
        // a click elsewhere, Enter or Esc closes it
        if close || (response.clicked() && near_line.is_none()) {
            state.range_edit = None;
        }
    }
    if response.drag_started_by(egui::PointerButton::Primary) && over.is_some() {
        state.range_drag = over;
        state.range_edit = None;
        state.drag_owner = Some(response.id);
    }
    let (id, g, z) = state.range_drag?;
    if state.drag_owner != Some(response.id) {
        return None;
    }
    if response.drag_stopped() || !response.dragged() {
        state.range_drag = None;
        return Some(None);
    }
    let w = xf.to_world(response.interact_pointer_pos()?);
    match g {
        RangeGrip::Left | RangeGrip::Right => {
            let ends = state.range_ends.entry(section).or_insert((ex0, ex1));
            if g == RangeGrip::Left {
                ends.0 = w.x.min(ends.1 - 0.5);
            } else {
                ends.1 = w.x.max(ends.0 + 0.5);
            }
            Some(None)
        }
        RangeGrip::Cut | RangeGrip::Depth => {
            let y = (w.y * 100.0).round() / 100.0;
            let is_cut = g == RangeGrip::Cut;
            let r = doc.edit_merged(
                id,
                if is_cut {
                    "Plan cut height"
                } else {
                    "Plan view depth"
                },
                |e| {
                    if let ElementKind::View(v) = &mut e.kind {
                        if is_cut {
                            if let ViewKind::Plan { cut_height, .. } = &mut v.kind {
                                *cut_height = (y - z).max(0.1);
                            }
                        } else {
                            v.graphics.range.view_depth = Some((z - y).max(0.0));
                        }
                    }
                },
            );
            state.status = Some(if is_cut {
                format!("Cut height {}", crate::units::len((y - z).max(0.1)))
            } else {
                format!("View depth {}", crate::units::len((z - y).max(0.0)))
            });
            Some(r.err().map(|e| e.to_string()))
        }
    }
}

/// What a grip of a plan's range in a section moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RangeGrip {
    Cut,
    Depth,
    Left,
    Right,
}

/// Handles on a selected section or elevation line. Returns `Some` while a
/// handle is being dragged (the pane skips its other input then).
fn drag_section_line(
    doc: &mut Document,
    painter: &egui::Painter,
    xf: &Xf,
    response: &egui::Response,
    state: &mut PlanState,
    selection: Option<ElementId>,
) -> Option<Option<String>> {
    let id = selection?;
    // a detail view's box has grips of its own, not its parent's line
    let Some(ElementKind::View(View {
        kind: ViewKind::Section { start, end, .. },
        callout: None,
        ..
    })) = doc.model().get(id).map(|e| &e.kind)
    else {
        state.drag = None;
        return None;
    };
    let (start, end) = (*start, *end);
    let handles = [
        (Handle::Start, start),
        (Handle::End, end),
        (Handle::Line, (start + end) / 2.0),
    ];
    let accent = crate::theme::interaction();
    for (h, p) in handles {
        let c = xf.to_screen(p);
        if h == Handle::Line {
            painter.circle(c, 5.0, Color32::WHITE, Stroke::new(1.5, accent));
        } else {
            painter.rect(
                Rect::from_center_size(c, Vec2::splat(9.0)),
                0.0,
                Color32::WHITE,
                Stroke::new(1.5, accent),
                egui::StrokeKind::Middle,
            );
        }
    }
    if response.drag_started_by(egui::PointerButton::Primary) {
        // where the button went down, not where the drag was recognised
        let p = painter
            .ctx()
            .input(|i| i.pointer.press_origin())
            .or(response.interact_pointer_pos())?;
        state.drag = handles
            .iter()
            .find(|(_, q)| xf.to_screen(*q).distance(p) < 10.0)
            .map(|(h, _)| (*h, xf.to_world(p), start, end));
        state.drag_owner = Some(response.id);
    }
    if state.drag.is_some() && state.drag_owner != Some(response.id) {
        return None;
    }
    let (h, grab, s0, e0) = state.drag?;
    if response.drag_stopped() || !response.dragged() {
        state.drag = None;
        return Some(None);
    }
    let p = xf.to_world(response.interact_pointer_pos()?);
    let snap = |v: DVec2| (v / 0.05).round() * 0.05;
    let (s1, e1) = match h {
        Handle::Start => (snap(p), e0),
        Handle::End => (s0, snap(p)),
        Handle::Line => {
            let d = snap(p - grab);
            (s0 + d, e0 + d)
        }
    };
    if s1.distance(e1) < 0.2 {
        return Some(None);
    }
    let r = doc.edit_merged(id, "Move section line", |e| {
        if let ElementKind::View(View {
            kind: ViewKind::Section { start, end, .. },
            ..
        }) = &mut e.kind
        {
            (*start, *end) = (s1, e1);
        }
    });
    Some(r.err().map(|e| e.to_string()))
}

/// This frame's wheel input, split as touchpads expect (MU24, MU25): a
/// two-finger scroll pans, returned as screen points the view follows; a
/// mouse wheel and a pinch zoom, returned as a zoom amount in the units of
/// `smooth_scroll_delta.y`.
///
/// Windows reports a precision touchpad's scroll in lines, as a wheel's,
/// so the unit alone can't tell them apart: a wheel notch is a whole line
/// straight up or down, a touchpad sends fractions of lines and sideways
/// steps. Once a gesture shows itself as a touchpad's, the rest of it
/// (within 0.4 s) pans too.
pub(crate) fn wheel(ui: &egui::Ui) -> (egui::Vec2, f32) {
    let id = egui::Id::new("touchpad-gesture");
    let now = ui.input(|i| i.time);
    let last: f64 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(-10.0);
    let mut seen = None;
    let out = ui.input(|i| {
        let mut pan = egui::Vec2::ZERO;
        let mut zoom = 0.0;
        for e in &i.raw.events {
            if let egui::Event::MouseWheel {
                unit,
                delta,
                modifiers,
                ..
            } = e
            {
                if modifiers.ctrl || modifiers.command {
                    // a pinch and Ctrl+wheel are in zoom_delta already
                    continue;
                }
                let whole = |v: f32| (v - v.round()).abs() < 1e-3;
                let touchpad = match unit {
                    egui::MouseWheelUnit::Point => true,
                    egui::MouseWheelUnit::Line => {
                        delta.x.abs() > 1e-3 || !whole(delta.y) || now - last < 0.4
                    }
                    egui::MouseWheelUnit::Page => false,
                };
                if touchpad {
                    seen = Some(now);
                    pan += match unit {
                        egui::MouseWheelUnit::Point => *delta,
                        _ => *delta * 40.0,
                    };
                } else {
                    zoom += match unit {
                        egui::MouseWheelUnit::Page => delta.y * 400.0,
                        _ => delta.y * 40.0,
                    };
                }
            }
        }
        let pinch = i.zoom_delta();
        if (pinch - 1.0).abs() > 1e-4 {
            zoom += (pinch - 1.0) * 500.0;
        }
        (pan, zoom)
    });
    if let Some(t) = seen {
        if t - last > 0.4 {
            crate::actlog::line("wheel: a touchpad scroll, panning");
        }
        ui.ctx().data_mut(|d| d.insert_temp(id, t));
    }
    out
}

/// Centre and zoom that fit a drawing in the pane.
/// The column of zoom and pan buttons at a drawing area's top right; the
/// camera it asks for, if any.
pub(crate) fn nav_column(
    ui: &egui::Ui,
    rect: Rect,
    view: ElementId,
    fit_to: impl Fn() -> (DVec2, f32),
    fit_sel: Option<(DVec2, f32)>,
    center: DVec2,
    scale: f32,
) -> Option<(DVec2, f32)> {
    let (out, look) = nav_input(ui, rect, view, fit_to, fit_sel, center, scale);
    if let Some(look) = look {
        nav_draw(ui, &look);
    }
    out
}

/// How the zoom column looks this frame, to draw it once what lies
/// under it is drawn (a sheet's paper, MU25).
pub(crate) struct NavLook {
    rect: Rect,
    column: Rect,
    fade: f32,
    buttons: Vec<(Rect, &'static str, bool)>,
}

/// The zoom column's clicks and drags: the camera asked for, and how to
/// draw it with [`nav_draw`].
pub(crate) fn nav_input(
    ui: &egui::Ui,
    rect: Rect,
    view: ElementId,
    fit_to: impl Fn() -> (DVec2, f32),
    fit_sel: Option<(DVec2, f32)>,
    center: DVec2,
    scale: f32,
) -> (Option<(DVec2, f32)>, Option<NavLook>) {
    let size = 28.0;
    let x = rect.right() - size - 10.0;
    let y0 = rect.top() + 10.0;
    // a short area cuts the column off at its edge rather than taking it
    // away (MU40, as Blender's)
    if rect.width() < 200.0 || rect.height() < size + 20.0 {
        return (None, None);
    }
    let column = Rect::from_min_size(
        egui::pos2(x - 3.0, y0 - 3.0),
        egui::vec2(size + 6.0, 5.0 * size + 6.0),
    )
    .intersect(rect);
    let near = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|h| column.expand(40.0).contains(h));
    let fade = if near { 1.0 } else { 0.45 };
    let mut out = None;
    let mut look = NavLook {
        rect,
        column,
        fade,
        buttons: vec![],
    };
    let buttons = [
        ("zoom-in", "Zoom in: click a step, or drag up and down"),
        ("zoom-out", "Zoom out: click a step, or drag up and down"),
        ("frame-all", "Fit the drawing"),
        ("frame-selection", "Frame the selection"),
        ("hand", "Drag to pan"),
    ];
    for (i, (icon, tip)) in buttons.iter().enumerate() {
        let r = Rect::from_min_size(egui::pos2(x, y0 + i as f32 * size), egui::vec2(size, size));
        // one cut off by a short area is not there to click
        if r.bottom() > rect.bottom() {
            continue;
        }
        let resp = ui
            .interact(
                r,
                ui.id().with(("nav2d", view, i)),
                egui::Sense::click_and_drag(),
            )
            .on_hover_text(*tip);
        look.buttons.push((r, icon, resp.hovered()));
        let zoom = |by: f32| {
            // plans count points per metre, sheets per millimetre (MU25)
            let k = (scale * by).clamp(0.05, 5000.0);
            Some((center, k))
        };
        match i {
            // a click steps; a drag up or down zooms smoothly, as the 3D
            // view's zoom button does (MU20)
            0 | 1 if resp.dragged() => {
                let d = resp.drag_delta().y;
                out = zoom((1.0 - d * 0.01).clamp(0.5, 2.0));
            }
            0 if resp.clicked() => out = zoom(1.25),
            1 if resp.clicked() => out = zoom(1.0 / 1.25),
            2 if resp.clicked() => out = Some(fit_to()),
            3 if resp.clicked() => out = fit_sel,
            4 if resp.dragged() => {
                let d = resp.drag_delta() / scale;
                out = Some((center - DVec2::new(d.x as f64, -d.y as f64), scale));
            }
            _ => {}
        }
    }
    (out, Some(look))
}

/// Draw the zoom column [`nav_input`] read.
pub(crate) fn nav_draw(ui: &egui::Ui, look: &NavLook) {
    let p = crate::theme::Palette::of(ui.ctx());
    let fade = look.fade;
    // on the pane's own layer, so windows and pop-ups cover it (MU23);
    // dark paper is told to leave it alone, as it turns the drawing over
    // but never the controls (MU20)
    let painter = ui.painter().clone().with_clip_rect(look.rect);
    let first = painter.add(egui::Shape::Noop);
    painter.rect(
        look.column,
        8.0,
        // all but solid, faded or not: the drawing's lines no longer run
        // over its buttons (MU39); only its border and icons fade
        p.panel.gamma_multiply(0.94),
        egui::Stroke::new(1.0, p.border.gamma_multiply(fade)),
        egui::StrokeKind::Inside,
    );
    for (r, icon, hovered) in &look.buttons {
        if *hovered {
            painter.rect_filled(r.shrink(2.0), 6.0, p.accent.gamma_multiply(0.15));
        }
        crate::svgicon::paint(&painter, r.shrink(6.0), icon, p.text.gamma_multiply(fade));
    }
    let last = painter.add(egui::Shape::Noop);
    keep_colours(ui.ctx(), painter.layer_id(), first, last);
}

/// Shapes `first..=last` on `layer` keep their colours when dark paper
/// turns the drawing over (the zoom column's), this frame.
pub(crate) fn keep_colours(
    ctx: &egui::Context,
    layer: egui::LayerId,
    first: egui::layers::ShapeIdx,
    last: egui::layers::ShapeIdx,
) {
    let id = egui::Id::new("paper.keep");
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let list = d.get_temp_mut_or_default::<(u64, Vec<(egui::LayerId, usize, usize)>)>(id);
        if list.0 != pass {
            *list = (pass, vec![]);
        }
        list.1.push((layer, first.0, last.0));
    });
}

/// The shapes on `layer` dark paper leaves alone this frame.
pub(crate) fn kept_colours(ctx: &egui::Context, layer: egui::LayerId) -> Vec<(usize, usize)> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| {
        d.get_temp::<(u64, Vec<(egui::LayerId, usize, usize)>)>(egui::Id::new("paper.keep"))
    })
    .filter(|l| l.0 == pass)
    .map(|l| {
        l.1.into_iter()
            .filter(|r| r.0 == layer)
            .map(|r| (r.1, r.2))
            .collect()
    })
    .unwrap_or_default()
}

/// Each 3D crop box as a rectangle on `view`'s drawing: its footprint
/// in a plan, its extent across a section.
fn crop_rects(model: &creabim_core::Model, view: ElementId) -> Vec<(ElementId, DVec2, DVec2)> {
    let Some(frame) = creabim_core::DrawingFrame::of(model, view) else {
        return vec![];
    };
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::CropBox(c) => {
                let mut lo = DVec2::splat(f64::MAX);
                let mut hi = DVec2::splat(f64::MIN);
                for i in 0..8 {
                    let p = DVec3::new(
                        if i & 1 == 0 { c.min.x } else { c.max.x },
                        if i & 2 == 0 { c.min.y } else { c.max.y },
                        if i & 4 == 0 { c.min.z } else { c.max.z },
                    );
                    let d = frame.to_drawing(p);
                    lo = lo.min(d);
                    hi = hi.max(d);
                }
                Some((e.id, lo, hi))
            }
            _ => None,
        })
        .collect()
}

fn fit(d: &Drawing, rect: Rect) -> (DVec2, f32) {
    match d.bounds() {
        Some((lo, hi)) => {
            let size = (hi - lo).max(DVec2::splat(1.0));
            let scale = (rect.width() as f64 / size.x).min(rect.height() as f64 / size.y) * 0.85;
            ((lo + hi) / 2.0, scale.clamp(2.0, 2000.0) as f32)
        }
        None => (DVec2::ZERO, 45.0),
    }
}

/// A, B, … Z, AA, AB, …
fn section_letter(n: usize) -> String {
    let mut n = n;
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (n % 26) as u8) as char);
        if n < 26 {
            break s;
        }
        n = n / 26 - 1;
    }
}

static PLAN_GRID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static PLAN_AXES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// Thin lines (Revit's and PilonDesigner's TL): every line drawn one
/// pixel wide on screen, whatever its pen, for close work. Sheets, prints
/// and PDFs keep their weights.
static THIN_LINES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Thin lines on screen, for this frame.
pub fn set_thin_lines(on: bool) {
    THIN_LINES.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn thin_lines() -> bool {
    THIN_LINES.load(std::sync::atomic::Ordering::Relaxed)
}

/// The settings' grid behind drawings and X/Y lines in plans, for this
/// frame.
pub fn set_plan_look(grid: bool, axes: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    PLAN_GRID.store(grid, Relaxed);
    PLAN_AXES.store(axes, Relaxed);
}

fn plan_look() -> (bool, bool) {
    use std::sync::atomic::Ordering::Relaxed;
    (PLAN_GRID.load(Relaxed), PLAN_AXES.load(Relaxed))
}

/// The model's X axis (red) and Y axis (green) through the origin, toned
/// well down so they place the building without competing with it.
fn draw_origin_axes(painter: &egui::Painter, xf: &Xf) {
    let r = xf.rect;
    let o = xf.to_screen(DVec2::ZERO);
    if (r.top()..=r.bottom()).contains(&o.y) {
        painter.line_segment(
            [egui::pos2(r.left(), o.y), egui::pos2(r.right(), o.y)],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(214, 72, 72, 70)),
        );
    }
    if (r.left()..=r.right()).contains(&o.x) {
        painter.line_segment(
            [egui::pos2(o.x, r.top()), egui::pos2(o.x, r.bottom())],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(70, 160, 80, 70)),
        );
    }
}

fn draw_metric_grid(painter: &egui::Painter, xf: &Xf) {
    let step = if xf.scale > 30.0 {
        1.0
    } else if xf.scale > 6.0 {
        5.0
    } else {
        25.0
    };
    let (lo, hi) = xf.world_bounds();
    // a camera gone out of the world (a point typed with a slip) would
    // step for ever: past 2^53 adding a metre changes nothing
    if !(lo.is_finite() && hi.is_finite()) || lo.abs().max(hi.abs()).max_element() > 1e9 {
        return;
    }
    let stroke = Stroke::new(1.0, Color32::from_gray(236));
    let mut x = (lo.x / step).floor() * step;
    while x <= hi.x {
        painter.line_segment(
            [
                xf.to_screen(DVec2::new(x, lo.y)),
                xf.to_screen(DVec2::new(x, hi.y)),
            ],
            stroke,
        );
        x += step;
    }
    let mut y = (lo.y / step).floor() * step;
    while y <= hi.y {
        painter.line_segment(
            [
                xf.to_screen(DVec2::new(lo.x, y)),
                xf.to_screen(DVec2::new(hi.x, y)),
            ],
            stroke,
        );
        y += step;
    }
}

/// Draw one drawing item. `mm` is drawing units per paper millimetre, which
/// sizes hatching and annotations.
/// A view's graphic overrides for one element, as the working view draws
/// them (MU27: they only showed on sheets and in PDF).
#[derive(Clone, Copy, Debug)]
pub struct Ovr {
    /// 0 drawn fully, 1 gone: halftone and transparency.
    pub fade: f32,
    pub colour: Option<Color32>,
    pub hatch_off: bool,
    /// Projection and cut pens, as factors of the view's own.
    pub proj: f32,
    pub cut: f32,
    pub dashed: bool,
    /// Every line in one very thin pen, whatever its own: the building
    /// and the other trades' objects under a trade's drawing.
    pub thin: bool,
    /// A see-through fill (Výplň): its hatch alone, nothing under it.
    pub clear: bool,
    /// What is set by state, over all the above: cut, seen, covered and
    /// over the cut, as [`creabim_core::display::LineState::ALL`].
    pub states: [StateOvr; 4],
}

/// How the lines and fills of one state are set for an element.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StateOvr {
    /// Pixels.
    pub width: Option<f32>,
    pub colour: Option<Color32>,
    /// Its dashes and gaps, as many as are not zero after the last;
    /// `Some(None)` solid.
    pub dashes: Option<Option<[f64; DASHES]>>,
    /// `Some(None)` neither colour nor hatch.
    pub fill: Option<Option<[f32; 3]>>,
}

/// The most dashes and gaps of a line type the working view keeps apart.
const DASHES: usize = 8;

impl StateOvr {
    fn of(l: &creabim_core::display::StateLook, px: impl Fn(f64) -> f64) -> StateOvr {
        use creabim_core::display::StateFill;
        StateOvr {
            width: l.weight.map(|w| match w {
                creabim_core::styles::Weight::Mm(mm) => px(mm) as f32,
                // (resolved to millimetres by the caller)
                creabim_core::styles::Weight::Pen(_) => 1.0,
            }),
            colour: l.colour.map(|c| crate::annotate::color32(c.0)),
            dashes: l.pattern.as_ref().map(|p| {
                p.dashes().map(|d| {
                    let mut a = [0.0; DASHES];
                    // whole pairs only, so a dash is never read as a gap
                    for (k, x) in d.iter().take(DASHES).enumerate() {
                        a[k] = *x;
                    }
                    a
                })
            }),
            fill: l.fill.map(|f| match f {
                StateFill::None => None,
                StateFill::Colour(c) => Some(c.0),
            }),
        }
    }
}

impl Default for Ovr {
    fn default() -> Self {
        Self {
            fade: 0.0,
            colour: None,
            hatch_off: false,
            proj: 1.0,
            cut: 1.0,
            dashed: false,
            thin: false,
            clear: false,
            states: Default::default(),
        }
    }
}

/// The overrides view `view` sets, element by element: its categories'
/// first, then its own elements'. Empty when it sets none.
pub fn view_overrides(model: &creabim_core::Model, view: ElementId) -> HashMap<ElementId, Ovr> {
    use creabim_core::styles::Target;
    let mut out = HashMap::new();
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return out;
    };
    // a see-through fill drawn in this view: its hatch alone
    for e in model.iter() {
        if let ElementKind::Detail(d) = &e.kind {
            if d.view == view && creabim_geom::detail::fill_clear(d) {
                out.insert(
                    e.id,
                    Ovr {
                        clear: true,
                        ..Ovr::default()
                    },
                );
            }
        }
    }
    let w = creabim_core::styles::view_weights(model, v);
    let cutters = creabim_core::visibility::cutters(model);
    // (networks and pipes below get their colours whether or not the
    // view sets overrides of its own)
    for e in model.iter().filter(|_| !v.look.overrides.is_empty()) {
        let Some(cat) = creabim_core::visibility::Category::of(e, &cutters) else {
            continue;
        };
        let mut list: Vec<&creabim_core::styles::Override> = v
            .look
            .overrides
            .iter()
            .filter(|o| match o.target {
                Target::Category(c) => cat.is_in(c),
                Target::Element(id) => id == e.id,
            })
            .collect();
        if list.is_empty() {
            continue;
        }
        list.sort_by_key(|o| match o.target {
            Target::Category(c) => u8::from(c == cat),
            Target::Element(_) => 2,
        });
        let mut r = Ovr::default();
        for o in list {
            if let Some(x) = o.weight {
                r.proj = (x.mm(&w) / w.projection.max(1e-6)) as f32;
            }
            if let Some(x) = o.cut_weight {
                r.cut = (x.mm(&w) / w.cut.max(1e-6)) as f32;
            }
            if let Some(c) = o.colour {
                let [a, b, d] = c.0;
                r.colour = Some(Color32::from_rgb(
                    (a * 255.0) as u8,
                    (b * 255.0) as u8,
                    (d * 255.0) as u8,
                ));
            }
            if let Some(pat) = &o.pattern {
                r.dashed = !matches!(pat, creabim_core::styles::LinePattern::Solid);
            }
            if o.halftone {
                r.fade = 1.0 - (1.0 - r.fade) * 0.5;
            }
            if let Some(t) = o.transparency {
                r.fade = 1.0 - (1.0 - r.fade) * (1.0 - t);
            }
            if let Some(h) = o.hatch {
                r.hatch_off = !h;
            }
        }
        r.proj = r.proj.clamp(0.2, 6.0);
        r.cut = r.cut.clamp(0.2, 6.0);
        r.clear = out.get(&e.id).is_some_and(|o| o.clear);
        out.insert(e.id, r);
    }
    // a services drawing's pipes: lines in their system's colour, the
    // dashed and dotted ones dashed here (paper has each its line type)
    if creabim_core::viewmodes::DisplayMode::of(v) == creabim_core::viewmodes::DisplayMode::Services
    {
        for e in model.iter() {
            let ElementKind::Pipe(p) = &e.kind else {
                continue;
            };
            let r = out.entry(e.id).or_default();
            if r.colour.is_none() {
                let [a, b, d] = creabim_geom::mep::color_in(model, e.id, p);
                r.colour = Some(Color32::from_rgb(
                    (a * 255.0) as u8,
                    (b * 255.0) as u8,
                    (d * 255.0) as u8,
                ));
            }
            r.dashed |= !p.kind().is_air() && p.system_def().and_then(|s| s.dashes()).is_some();
            if r.proj == 1.0 {
                let pen = if p.kind().is_air() {
                    creabim_geom::looks::DUCT_LINE
                } else {
                    creabim_geom::looks::PIPE_LINE
                };
                r.proj = (pen / w.projection.max(1e-6)) as f32;
            }
        }
        // what sits on a pipe in the pipe's colour (George 2026-12-04)
        for e in model.iter() {
            let ElementKind::Valve(x) = &e.kind else {
                continue;
            };
            let Some(p) = x.host(model) else {
                continue;
            };
            let r = out.entry(e.id).or_default();
            if r.colour.is_none() {
                let [a, b, d] = creabim_geom::mep::color_in(model, x.pipe, p);
                r.colour = Some(Color32::from_rgb(
                    (a * 255.0) as u8,
                    (b * 255.0) as u8,
                    (d * 255.0) as u8,
                ));
            }
        }
        // a trade's own equipment in the medium pen, other objects very
        // thin (George 2026-11-22), as on paper
        if !v.coordination {
            use creabim_core::viewmodes::{Trade, OWN_EQUIPMENT, THIN};
            for e in model.iter() {
                if !matches!(e.kind, ElementKind::Object(_)) {
                    continue;
                }
                let own = match v.trade {
                    Some(t) => t.owns(model, e),
                    None => Trade::ALL.iter().any(|t| t.owns(model, e)),
                };
                let r = out.entry(e.id).or_default();
                if r.proj == 1.0 {
                    let mm = if own { OWN_EQUIPMENT } else { THIN };
                    r.proj = (mm / w.projection.max(1e-6)) as f32;
                }
                if own {
                    r.fade = 0.0;
                } else {
                    // as thin and light as the building (George 2026-11-23)
                    r.thin = true;
                    if r.fade < 0.5 {
                        r.fade = 1.0 - (1.0 - r.fade) * 0.5;
                    }
                }
            }
            // the building: all its lines alike, door swings and lines
            // over the cut too
            let cutters = creabim_core::visibility::cutters(model);
            for e in model.iter() {
                if creabim_core::visibility::Category::of(e, &cutters).is_some_and(|c| {
                    creabim_core::viewmodes::BUILDING
                        .iter()
                        .any(|b| c.is_in(*b))
                        || c == creabim_core::visibility::Category::RoofFraming
                }) {
                    out.entry(e.id).or_default().thin = true;
                }
            }
        }
        // a downpipe in a plumbing drawing is its rainwater stack, drawn
        // in full (George 2026-12-13)
        if v.trade
            .is_none_or(|t| t.shows(creabim_core::mep::SystemKind::Storm))
        {
            for e in model.iter().filter(|e| creabim_geom::looks::is_downpipe(e)) {
                let r = out.entry(e.id).or_default();
                r.fade = 0.0;
                r.thin = false;
            }
        }
    }
    // utility networks: their kind's colour (a little lighter, so a dark
    // sewer reads on the screen; paper gets the exact one), dashed, heavy
    // where proposed
    // (dashed as pieces already, see creabim_geom::netlines); the site
    // plan's symbols the same, thin
    for e in model.iter() {
        let (rgb, weight) = match &e.kind {
            ElementKind::Sketch(creabim_core::Sketch { net: Some(n), .. }) => {
                (n.kind.rgb(), n.weight())
            }
            ElementKind::Sketch(creabim_core::Sketch { mark: Some(m), .. }) => (m.rgb(), 0.25),
            _ => continue,
        };
        let r = out.entry(e.id).or_default();
        if r.colour.is_none() {
            let [a, b, d] = rgb.map(|c| c + (1.0 - c) * 0.3);
            r.colour = Some(Color32::from_rgb(
                (a * 255.0) as u8,
                (b * 255.0) as u8,
                (d * 255.0) as u8,
            ));
        }
        r.dashed = false;
        if r.proj == 1.0 {
            r.proj = (weight / w.projection.max(1e-6)) as f32;
        }
    }
    // what stands on the plot (a water meter shaft, a chamber, a meter
    // pillar…): its network's colour, heavy where proposed, thin where
    // existing, in every drawing that shows it (George 2026-11-29)
    for e in model.iter() {
        if !creabim_geom::siteobjects::is_site_object(model, e) {
            continue;
        }
        let r = out.entry(e.id).or_default();
        if let Some(k) = creabim_geom::siteobjects::network(model, e) {
            let [a, b, d] = k.rgb().map(|c| c + (1.0 - c) * 0.3);
            r.colour = Some(Color32::from_rgb(
                (a * 255.0) as u8,
                (b * 255.0) as u8,
                (d * 255.0) as u8,
            ));
        }
        r.thin = false;
        r.fade = 0.0;
        r.dashed = false;
        r.proj = (creabim_geom::siteobjects::weight(e) / w.projection.max(1e-6)) as f32;
    }
    // what is set for elements, types and categories by state (George
    // 2026-12-21), over all of it
    let resolved = creabim_core::styles::resolved(model, v);
    for (id, look) in creabim_geom::looks::state_looks(model, &resolved) {
        use creabim_core::display::LineState;
        let r = out.entry(id).or_default();
        for (k, s) in LineState::ALL.into_iter().enumerate() {
            let mut l = look.state(s).clone();
            l.weight = l.weight.map(|x| creabim_core::styles::Weight::Mm(x.mm(&w)));
            r.states[k] = StateOvr::of(&l, |mm| {
                // the widths the view gives its own pens
                if s == LineState::Cut {
                    (1.8 * mm / w.cut.max(1e-6)).clamp(0.4, 12.0)
                } else {
                    (mm / w.projection.max(1e-6)).clamp(0.4, 12.0)
                }
            });
        }
    }
    out
}

/// The fire-dangerous spaces of the openings selected on `level`. Those
/// of the whole storey are worked out together by a worker (each opening
/// on its own took as long as all of them).
fn selected_pnps(
    workers: Option<&egui::Context>,
    model: &creabim_core::Model,
    level: ElementId,
    openings: &[ElementId],
    mm: f64,
) -> Vec<PlanItem> {
    use creabim_geom::firedistance::{items_of, spaces, Pnp};
    thread_local! {
        static KEPT: std::cell::RefCell<HashMap<ElementId, Later<u64, Vec<Pnp>>>> =
            std::cell::RefCell::new(HashMap::new());
    }
    KEPT.with_borrow_mut(|k| {
        let all = k
            .entry(level)
            .or_default()
            .get(workers, model.revision(), || {
                let model = model.clone();
                move || spaces(&model, Some(level), None)
            });
        all.into_iter()
            .flatten()
            .filter(|p| openings.iter().any(|id| p.members.contains(id)))
            .flat_map(|p| items_of(p, mm))
            .collect()
    })
}

pub fn draw_item(painter: &egui::Painter, xf: &Xf, item: &PlanItem, selected: bool, mm: f64) {
    draw_item_with(painter, xf, item, selected, mm, &Ovr::default());
}

/// An item in the state look set for it: its line in the weight, type and
/// colour chosen, what is not chosen as its pen has it, and its fill.
/// None when it has no line or fill of its own.
fn draw_state(
    painter: &egui::Painter,
    xf: &Xf,
    item: &PlanItem,
    s: &StateOvr,
    mm: f64,
    o: &Ovr,
) -> Option<()> {
    let plain = Ovr {
        states: Default::default(),
        ..*o
    };
    let (pen, pts) = match item {
        PlanItem::Fill {
            id, points, hatch, ..
        } => {
            match s.fill {
                Some(None) => {}
                Some(Some(rgb)) => {
                    let it = PlanItem::Fill {
                        id: *id,
                        points: points.clone(),
                        hatch: *hatch,
                        rgb: Some(rgb),
                    };
                    draw_item_with(painter, xf, &it, false, mm, &plain);
                }
                None => draw_item_with(painter, xf, item, false, mm, &plain),
            }
            return Some(());
        }
        PlanItem::Shade { points, rgb, .. } => {
            if let Some(c) = s.fill.unwrap_or(Some(*rgb)) {
                fill_polygon(painter, xf, points, crate::annotate::color32(c));
            }
            return Some(());
        }
        PlanItem::Line { pen, a, b, .. } => (pen, vec![xf.to_screen(*a), xf.to_screen(*b)]),
        PlanItem::Arc {
            pen,
            center,
            radius,
            start,
            end,
            ..
        } => (pen, arc_points(xf, *center, *radius, *start, *end)),
        PlanItem::Polygon { pen, points, .. } => {
            if *pen == Pen::Cut && s.fill != Some(None) {
                let c = s
                    .fill
                    .flatten()
                    .map_or(Color32::from_gray(150), crate::annotate::color32);
                fill_polygon(painter, xf, points, c);
            }
            let mut pts: Vec<Pos2> = points.iter().map(|p| xf.to_screen(*p)).collect();
            pts.extend(pts.first().copied());
            (pen, pts)
        }
        _ => return None,
    };
    let dark = matches!(pen, Pen::Cut | Pen::Overhead) || o.thin;
    let ink = s.colour.or(o.colour).unwrap_or(if dark {
        Color32::BLACK
    } else {
        Color32::from_gray(120)
    });
    let width = match (s.width, pen) {
        (Some(_), _) if thin_lines() => 1.0,
        (Some(w), _) => w,
        (None, _) if o.thin => 0.6,
        (None, Pen::Cut) => 1.8 * o.cut,
        (None, Pen::Projection | Pen::StairAbove { .. }) => o.proj,
        (None, _) => 1.0,
    };
    let screen = |d: &[f64]| d.iter().map(|d| d * 2.5).collect::<Vec<f64>>();
    let dashes = match (s.dashes, pen) {
        (Some(None), _) => None,
        (Some(Some(d)), _) => {
            let n = d.iter().rposition(|x| *x > 0.0).map_or(0, |k| k + 1);
            Some(screen(&d[..n]))
        }
        (None, Pen::Overhead) => Some(screen(&creabim_geom::paper::OVERHEAD_DASHES)),
        (None, Pen::StairAbove { hidden }) => {
            Some(screen(creabim_geom::paper::stair_above_dashes(*hidden)))
        }
        (None, Pen::Hidden | Pen::HiddenCut) => Some(vec![6.0, 4.0]),
        (None, Pen::Projection | Pen::Cut) if o.dashed => Some(vec![6.0, 4.0]),
        _ => None,
    };
    let stroke = Stroke::new(width, ink);
    match dashes {
        None => {
            painter.add(egui::Shape::line(pts, stroke));
        }
        Some(d) => {
            let v: Vec<DVec2> = pts
                .iter()
                .map(|p| DVec2::new(p.x as f64, p.y as f64))
                .collect();
            for piece in creabim_geom::looks::dash_polyline(&v, &d, width as f64) {
                let q: Vec<Pos2> = piece
                    .iter()
                    .map(|p| egui::pos2(p.x as f32, p.y as f32))
                    .collect();
                painter.add(egui::Shape::line(q, stroke));
            }
        }
    }
    Some(())
}

/// [`draw_item`] with a view's overrides for the element.
/// [`draw_item_with`] for an element drawn all in one thin pen (its
/// lines, arcs and outlines, each in its own line type); none for items
/// drawn as usual (fills, text).
fn draw_thin(painter: &egui::Painter, xf: &Xf, item: &PlanItem, o: &Ovr) -> Option<()> {
    const W: f32 = 0.6;
    let ink = o.colour.unwrap_or(Color32::BLACK);
    let stroke = Stroke::new(W, ink);
    let dashes_of = |pen: &Pen| -> Option<Vec<f64>> {
        match pen {
            Pen::Overhead => Some(
                creabim_geom::paper::OVERHEAD_DASHES
                    .iter()
                    .map(|d| d * 2.5)
                    .collect(),
            ),
            Pen::Hidden | Pen::HiddenCut => Some(vec![6.0, 4.0]),
            Pen::StairAbove { hidden } => Some(
                creabim_geom::paper::stair_above_dashes(*hidden)
                    .iter()
                    .map(|d| d * 2.5)
                    .collect(),
            ),
            Pen::Drafted(l) => l.kind.dashes().map(|d| d.iter().map(|x| x * 2.5).collect()),
            Pen::Projection if o.dashed => Some(vec![6.0, 4.0]),
            _ => None,
        }
    };
    let line = |pts: &[Pos2], pen: &Pen| match dashes_of(pen) {
        None => {
            painter.add(egui::Shape::line(pts.to_vec(), stroke));
        }
        Some(d) => {
            let v: Vec<DVec2> = pts
                .iter()
                .map(|p| DVec2::new(p.x as f64, p.y as f64))
                .collect();
            for piece in creabim_geom::looks::dash_polyline(&v, &d, W as f64) {
                let q: Vec<Pos2> = piece
                    .iter()
                    .map(|p| egui::pos2(p.x as f32, p.y as f32))
                    .collect();
                painter.add(egui::Shape::line(q, stroke));
            }
        }
    };
    match item {
        PlanItem::Line { pen, a, b, .. }
            if !matches!(pen, Pen::Guide | Pen::Grid | Pen::Underlay | Pen::Working) =>
        {
            line(&[xf.to_screen(*a), xf.to_screen(*b)], pen);
        }
        PlanItem::Arc {
            center,
            radius,
            start,
            end,
            pen,
            ..
        } if !matches!(pen, Pen::Underlay | Pen::Working) => {
            line(&arc_points(xf, *center, *radius, *start, *end), pen);
        }
        PlanItem::Polygon { pen, points, .. } if *pen != Pen::Cut => {
            let mut pts: Vec<Pos2> = points.iter().map(|p| xf.to_screen(*p)).collect();
            if let Some(f) = pts.first().copied() {
                pts.push(f);
            }
            line(&pts, pen);
        }
        _ => return None,
    }
    Some(())
}

pub fn draw_item_with(
    painter: &egui::Painter,
    xf: &Xf,
    item: &PlanItem,
    selected: bool,
    mm: f64,
    o: &Ovr,
) {
    // a turned site plan: the item turned as on paper, its text upright
    if xf.turn != 0.0 {
        let mut it = item.clone();
        creabim_geom::turn::turn_item_by(&mut it, xf.turn);
        return draw_item_with(painter, &xf.unturned(), &it, selected, mm, o);
    }
    // thin lines: cut and projection pens one pixel wide
    let thin = Ovr {
        cut: 1.0 / 1.8,
        proj: 1.0,
        ..*o
    };
    let o = if thin_lines() { &thin } else { o };
    // set for this state of the element by hand
    if let Some(k) = creabim_geom::looks::item_state(item) {
        let s = &o.states[k as usize];
        if !selected && *s != StateOvr::default() {
            if let Some(done) = draw_state(painter, xf, item, s, mm, o) {
                return done;
            }
        }
    }
    // the building under a trade's drawing: every line in one thin pen,
    // its line type kept
    if o.thin && !selected {
        if let Some(done) = draw_thin(painter, xf, item, o) {
            return done;
        }
    }
    let highlight = crate::theme::interaction();
    let ink = if selected {
        highlight
    } else {
        o.colour.unwrap_or(Color32::BLACK)
    };
    let grey = |g: u8| o.colour.unwrap_or(Color32::from_gray(g));
    let hatch = paper::HATCH_SPACING * mm;
    // annotation text is a fixed size on paper, so it scales with zoom
    let text_px = |size: f64| (size * mm * xf.scale as f64) as f32;
    match item {
        PlanItem::Fill {
            points,
            hatch: pattern,
            rgb,
            ..
        } => {
            let gray = (paper::hatch_fill(*pattern) * 255.0) as u8;
            let clear = o.clear && rgb.is_none();
            let fill = match (selected, rgb) {
                // a see-through fill picked: washed, what is under it seen
                (true, _) if clear => Color32::from_rgb(250, 178, 115).gamma_multiply(0.25),
                (true, _) => Color32::from_rgb(250, 205, 160),
                // Colour and hatch: the material's colour under it (MU32)
                (false, Some([r, g, b])) => {
                    Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
                }
                (false, None) => Color32::from_gray(gray),
            };
            let dense = hatch * xf.scale as f64 <= 3.0;
            if !clear || selected {
                fill_polygon(painter, xf, points, fill);
            } else if dense && *pattern != creabim_geom::plan::Hatch::Empty {
                // a see-through fill zoomed out past its hatch: washed in
                // the hatch's grey, so it is still seen where it is
                fill_polygon(
                    painter,
                    xf,
                    points,
                    Color32::from_gray(gray.min(200)).gamma_multiply(0.35),
                );
            }
            // skip hatching once it would be too dense to read, or when
            // the view turns it off
            if !dense && !o.hatch_off {
                let stroke = Stroke::new(0.6, grey(70));
                for (a, b) in creabim_geom::plan::hatch_lines_kept(*pattern, points, hatch).iter() {
                    painter.line_segment([xf.to_screen(*a), xf.to_screen(*b)], stroke);
                }
            }
        }
        PlanItem::Polygon { pen, points, .. } => {
            let pts: Vec<Pos2> = points.iter().map(|p| xf.to_screen(*p)).collect();
            match pen {
                Pen::Cut => {
                    let fill = if selected {
                        Color32::from_rgb(250, 205, 160)
                    } else {
                        Color32::from_gray(150)
                    };
                    // any outline, a curved wall's too (MU40): filled as a
                    // mesh, then its edge
                    if pts.len() > 4 {
                        fill_polygon(painter, xf, points, fill);
                        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.6 * o.cut, ink)));
                    } else {
                        painter.add(egui::Shape::convex_polygon(
                            pts,
                            fill,
                            Stroke::new(1.6 * o.cut, ink),
                        ));
                    }
                }
                // dashed pens edge by edge, as lines are (a wall cupboard
                // over the cut drew solid, George 2026-11-22)
                Pen::Overhead
                | Pen::Hidden
                | Pen::HiddenCut
                | Pen::Drafted(_)
                | Pen::Grid
                | Pen::StairAbove { .. } => {
                    let n = points.len();
                    for i in 0..n {
                        let line = PlanItem::Line {
                            id: item.id(),
                            pen: *pen,
                            a: points[i],
                            b: points[(i + 1) % n],
                        };
                        draw_item_with(painter, xf, &line, selected, mm, o);
                    }
                }
                _ => {
                    let (w, c) = if selected {
                        (2.0, highlight)
                    } else {
                        (1.0 * o.proj, grey(120))
                    };
                    painter.add(egui::Shape::closed_line(pts, Stroke::new(w, c)));
                }
            }
        }
        PlanItem::Line { pen, a, b, .. } => {
            let (a, b) = (xf.to_screen(*a), xf.to_screen(*b));
            match pen {
                Pen::Guide => {
                    if let Some((a, b)) = clip_to_rect(a, b, painter.clip_rect()) {
                        let (w, c) = if selected {
                            (2.0, highlight)
                        } else {
                            (1.0, GUIDE_COLOR)
                        };
                        painter.extend(egui::Shape::dashed_line(
                            &[a, b],
                            Stroke::new(w, c),
                            6.0,
                            4.0,
                        ));
                    }
                }
                Pen::Grid => {
                    let (w, c) = if selected {
                        (2.0, highlight)
                    } else {
                        (1.0, Color32::from_rgb(120, 140, 170))
                    };
                    painter.extend(egui::Shape::dashed_line(
                        &[a, b],
                        Stroke::new(w, c),
                        12.0,
                        4.0,
                    ));
                }
                Pen::Underlay => {
                    painter.line_segment([a, b], Stroke::new(1.0, UNDERLAY_COLOR));
                }
                // a working outline (kind of surface): halftone, but its
                // element's own, so it shows when selected
                Pen::Working => {
                    let (w, c) = if selected {
                        (2.0, highlight)
                    } else {
                        (1.2, UNDERLAY_COLOR)
                    };
                    painter.extend(egui::Shape::dashed_line(
                        &[a, b],
                        Stroke::new(w, c),
                        8.0,
                        3.0,
                    ));
                }
                Pen::Projection => {
                    let (w, c) = if selected {
                        (2.0, highlight)
                    } else {
                        (1.0 * o.proj, grey(120))
                    };
                    if o.dashed {
                        painter.extend(egui::Shape::dashed_line(
                            &[a, b],
                            Stroke::new(w, c),
                            6.0,
                            4.0,
                        ));
                    } else {
                        painter.line_segment([a, b], Stroke::new(w, c));
                    }
                }
                Pen::Cut => {
                    if o.dashed {
                        painter.extend(egui::Shape::dashed_line(
                            &[a, b],
                            Stroke::new(1.8 * o.cut, ink),
                            6.0,
                            4.0,
                        ));
                    } else {
                        painter.line_segment([a, b], Stroke::new(1.8 * o.cut, ink));
                    }
                }
                Pen::Overhead => {
                    let (w, c) = if selected {
                        (2.0, highlight)
                    } else {
                        (1.0, ink)
                    };
                    let v = |p: egui::Pos2| DVec2::new(p.x as f64, p.y as f64);
                    let dashes = creabim_geom::paper::OVERHEAD_DASHES.map(|d| d * 2.5);
                    for piece in
                        creabim_geom::looks::dash_polyline(&[v(a), v(b)], &dashes, w as f64)
                    {
                        if let [p, .., q] = piece[..] {
                            painter.line_segment(
                                [
                                    egui::pos2(p.x as f32, p.y as f32),
                                    egui::pos2(q.x as f32, q.y as f32),
                                ],
                                Stroke::new(w, c),
                            );
                        }
                    }
                }
                Pen::StairAbove { hidden } => {
                    // the projection's weight, dash-dot (STN 01 3420, 5.9.3 d)
                    let (w, c) = if selected {
                        (2.0, highlight)
                    } else {
                        (1.0 * o.proj, grey(120))
                    };
                    let v = |p: egui::Pos2| DVec2::new(p.x as f64, p.y as f64);
                    let dashes: Vec<f64> = creabim_geom::paper::stair_above_dashes(*hidden)
                        .iter()
                        .map(|d| d * 2.5)
                        .collect();
                    for piece in
                        creabim_geom::looks::dash_polyline(&[v(a), v(b)], &dashes, w as f64)
                    {
                        if let [p, .., q] = piece[..] {
                            painter.line_segment(
                                [
                                    egui::pos2(p.x as f32, p.y as f32),
                                    egui::pos2(q.x as f32, q.y as f32),
                                ],
                                Stroke::new(w, c),
                            );
                        }
                    }
                }
                Pen::Drafted(look) => {
                    // its pen's width on paper, in the steps the screen shows
                    let w = if selected {
                        2.0
                    } else {
                        (look.pen.mm() * 7.0).clamp(0.8, 3.5) as f32
                    };
                    let c = if selected { highlight } else { ink };
                    match look.kind.dashes() {
                        None => {
                            painter.line_segment([a, b], Stroke::new(w, c));
                        }
                        Some(d) => {
                            let v = |p: egui::Pos2| DVec2::new(p.x as f64, p.y as f64);
                            let dashes: Vec<f64> = d.iter().map(|d| d * 2.5).collect();
                            for piece in
                                creabim_geom::looks::dash_polyline(&[v(a), v(b)], &dashes, w as f64)
                            {
                                if let [p, .., q] = piece[..] {
                                    painter.line_segment(
                                        [
                                            egui::pos2(p.x as f32, p.y as f32),
                                            egui::pos2(q.x as f32, q.y as f32),
                                        ],
                                        Stroke::new(w, c),
                                    );
                                }
                            }
                        }
                    }
                }
                Pen::HiddenCut => {
                    let c = if selected { highlight } else { ink };
                    painter.extend(egui::Shape::dashed_line(
                        &[a, b],
                        Stroke::new(1.8 * o.cut, c),
                        9.0,
                        5.0,
                    ));
                }
                Pen::Hidden => {
                    let (w, c) = if selected {
                        (2.0, highlight)
                    } else {
                        (1.0, Color32::from_gray(110))
                    };
                    painter.extend(egui::Shape::dashed_line(
                        &[a, b],
                        Stroke::new(w, c),
                        6.0,
                        4.0,
                    ));
                }
                _ => {
                    painter.line_segment([a, b], Stroke::new(1.0, ink));
                }
            }
        }
        PlanItem::Arc {
            center,
            radius,
            start,
            end,
            pen,
            ..
        } => {
            let ink = if *pen == Pen::Underlay || (*pen == Pen::Working && !selected) {
                UNDERLAY_COLOR
            } else {
                ink
            };
            let pts = arc_points(xf, *center, *radius, *start, *end);
            match pen {
                // a drafted circle or arc: its pen's width and line type,
                // as a drafted line (George 2026-12-11)
                Pen::Drafted(look) => {
                    let w = if selected {
                        2.0
                    } else {
                        (look.pen.mm() * 7.0).clamp(0.8, 3.5) as f32
                    };
                    match look.kind.dashes() {
                        None => {
                            painter.add(egui::Shape::line(pts, Stroke::new(w, ink)));
                        }
                        Some(d) => {
                            let v: Vec<DVec2> = pts
                                .iter()
                                .map(|p| DVec2::new(p.x as f64, p.y as f64))
                                .collect();
                            let dashes: Vec<f64> = d.iter().map(|d| d * 2.5).collect();
                            for piece in creabim_geom::looks::dash_polyline(&v, &dashes, w as f64) {
                                let q: Vec<Pos2> = piece
                                    .iter()
                                    .map(|p| egui::pos2(p.x as f32, p.y as f32))
                                    .collect();
                                painter.add(egui::Shape::line(q, Stroke::new(w, ink)));
                            }
                        }
                    }
                }
                _ => {
                    painter.add(egui::Shape::line(pts, Stroke::new(1.0, ink)));
                }
            }
        }
        PlanItem::Label { at, text, .. } => {
            let p = xf.to_screen(*at);
            let blue = Color32::from_rgb(120, 140, 170);
            // short tags (grids, section marks) sit in a bubble; longer
            // labels such as level datums are plain text
            if creabim_geom::plan::is_bubble(text) {
                let r = 10.0 * creabim_geom::plan::bubble_scale(text) as f32;
                painter.circle(p, r, Color32::WHITE, Stroke::new(1.0, blue));
            }
            crate::annotate::text(
                painter,
                p,
                text,
                12.0,
                blue,
                0.0,
                paper::Anchor::Middle,
                &creabim_geom::annotation::TextLook::default(),
            );
        }
        PlanItem::Text {
            at,
            text,
            size,
            align,
            rgb,
            bold,
            ..
        } => {
            let px = text_px(*size);
            if px >= 4.0 {
                let colour = match rgb {
                    Some([r, g, b]) => {
                        Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
                    }
                    None => ink,
                };
                // in the drawings' face and letter width, as on paper
                let look = creabim_geom::annotation::TextLook {
                    bold: *bold,
                    ..Default::default()
                };
                let at = xf.to_screen(*at);
                crate::annotate::text(painter, at, text, px, colour, 0.0, *align, &look);
            }
        }
        PlanItem::Dimension {
            a,
            b,
            offset,
            text,
            look,
            witness,
            breaks,
            below,
            place,
            ..
        } => {
            let ink = crate::annotate::ink(look, selected, highlight);
            let d = (*a, *b, *offset, *witness, *place);
            draw_dimension(painter, xf, d, breaks, text, look, mm, ink);
            if let Some(t) = below {
                let g = dimension_geometry(*a, *b, *offset, *witness, look, mm).placed(place, mm);
                let px = crate::annotate::text_px(look, mm, xf);
                if g.back {
                    text_patch(painter, xf, &g, g.below_at, t, look, mm);
                }
                crate::annotate::text(
                    painter,
                    xf.to_screen(g.below_at),
                    t,
                    px,
                    ink,
                    g.angle,
                    paper::Anchor::Middle,
                    look,
                );
            }
        }
        PlanItem::Annotation { item, .. } => {
            let ink = crate::annotate::ink(&item.look, selected, highlight);
            crate::annotate::paint(painter, xf, item, ink, mm);
        }
        PlanItem::Tag {
            anchor,
            at,
            elbow,
            text,
            round,
            look,
            ..
        } => {
            let g = tag_geometry(*anchor, *at, *elbow, text, *round, look, mm);
            let pts: Vec<Pos2> = g.outline.iter().map(|p| xf.to_screen(*p)).collect();
            let ink = crate::annotate::ink(look, selected, highlight);
            if !g.leader.is_empty() {
                let line: Vec<Pos2> = g.leader.iter().map(|p| xf.to_screen(*p)).collect();
                painter.add(egui::Shape::line(line, Stroke::new(1.0, ink)));
                crate::annotate::paint_ends(painter, xf, &g.ends, ink);
            }
            if g.closed {
                painter.add(egui::Shape::convex_polygon(
                    pts,
                    Color32::WHITE,
                    Stroke::new(1.2, ink),
                ));
            } else if pts.len() > 1 {
                painter.add(egui::Shape::line(pts, Stroke::new(1.2, ink)));
            }
            if let Some(b) = &g.patch {
                let b: Vec<Pos2> = b.iter().map(|p| xf.to_screen(*p)).collect();
                painter.add(egui::Shape::convex_polygon(b, Color32::WHITE, Stroke::NONE));
            }
            if let Some((p, q)) = g.divider {
                painter.line_segment([xf.to_screen(p), xf.to_screen(q)], Stroke::new(1.0, ink));
            }
            let px = crate::annotate::text_px(look, mm, xf);
            for (p, t) in &g.texts {
                crate::annotate::text(
                    painter,
                    xf.to_screen(*p),
                    t,
                    px,
                    ink,
                    0.0,
                    paper::Anchor::Middle,
                    look,
                );
            }
        }
        PlanItem::Tint { points, rgb, .. } => {
            let c = if selected { [0.98, 0.70, 0.45] } else { *rgb };
            let a = (paper::TINT_ALPHA * 255.0) as u8;
            let fill = crate::annotate::color32(c).gamma_multiply_u8(a);
            fill_polygon(painter, xf, points, fill);
        }
        // a room shows only in its view's colours, and when it is selected
        PlanItem::Room { points, rgb, .. } => {
            if let Some(rgb) = rgb {
                let a = (paper::TINT_ALPHA * 255.0) as u8;
                let fill = crate::annotate::color32(*rgb).gamma_multiply_u8(a);
                fill_polygon(painter, xf, points, fill);
            }
            if selected {
                let wash = Color32::from_rgb(250, 178, 115).gamma_multiply(0.25);
                fill_polygon(painter, xf, points, wash);
                let pts: Vec<Pos2> = points.iter().map(|p| xf.to_screen(*p)).collect();
                painter.add(egui::Shape::closed_line(
                    pts,
                    Stroke::new(1.5, Color32::from_rgb(230, 120, 40)),
                ));
            }
        }
        PlanItem::Shade { points, rgb, .. } => {
            let c = if selected { [0.98, 0.85, 0.70] } else { *rgb };
            fill_polygon(painter, xf, points, crate::annotate::color32(c));
        }
        PlanItem::Curve {
            points,
            rgb,
            dashed,
            width,
            ..
        } => {
            let pts: Vec<Pos2> = points.iter().map(|p| xf.to_screen(*p)).collect();
            // 1.2 px the thin default, a wider one as much wider
            let px = 1.2 * (*width / creabim_geom::plan::CURVE_WIDTH).max(1.0) as f32;
            // selected, in the selection's colour like any other line (a
            // demolished door's yellow over its linework)
            let ink = if selected {
                highlight
            } else {
                crate::annotate::color32(*rgb)
            };
            let stroke = Stroke::new(px, ink);
            if *dashed {
                // dashes of a fixed length on paper
                let px = (mm * xf.scale as f64) as f32;
                let (dash, gap) = ((2.0 * px).max(3.0), (1.2 * px).max(2.0));
                painter.extend(egui::Shape::dashed_line(&pts, stroke, dash, gap));
            } else {
                painter.add(egui::Shape::line(pts, stroke));
            }
        }
        PlanItem::Image {
            raster,
            lo,
            hi,
            clip,
            ..
        } => {
            let rect = Rect::from_two_pos(xf.to_screen(*lo), xf.to_screen(*hi));
            let clip = clip.map(|(a, b)| Rect::from_two_pos(xf.to_screen(a), xf.to_screen(b)));
            crate::textures::paint(painter, rect, clip, raster);
        }
    }
}

/// An item drawn in X-ray: what holds others (walls, slabs, roofs,
/// masses) faint and see-through, and what is hidden inside them drawn
/// solid instead of dashed, as if nothing were in front.
fn draw_item_xray(
    painter: &egui::Painter,
    xf: &Xf,
    item: &PlanItem,
    selected: bool,
    mm: f64,
    model: &creabim_core::Model,
) {
    if xf.turn != 0.0 {
        let mut it = item.clone();
        creabim_geom::turn::turn_item_by(&mut it, xf.turn);
        return draw_item_xray(painter, &xf.unturned(), &it, selected, mm, model);
    }
    let host = || model.get(item.id()).is_some_and(|e| is_xray_host(&e.kind));
    match item {
        PlanItem::Fill { points, .. } if !selected && host() => {
            fill_polygon(
                painter,
                xf,
                points,
                Color32::from_gray(150).gamma_multiply(0.18),
            );
        }
        PlanItem::Polygon {
            pen: Pen::Cut,
            points,
            ..
        } if !selected && host() => {
            // filled as it is: a curved wall's band is not convex
            fill_polygon(
                painter,
                xf,
                points,
                Color32::from_gray(150).gamma_multiply(0.18),
            );
            let pts: Vec<Pos2> = points.iter().map(|p| xf.to_screen(*p)).collect();
            painter.add(egui::Shape::closed_line(
                pts,
                Stroke::new(1.2, Color32::from_gray(90)),
            ));
        }
        PlanItem::Line {
            pen: Pen::Cut,
            a,
            b,
            ..
        } if !selected && host() => {
            painter.line_segment(
                [xf.to_screen(*a), xf.to_screen(*b)],
                Stroke::new(1.2, Color32::from_gray(90)),
            );
        }
        PlanItem::Line {
            pen: Pen::Hidden,
            a,
            b,
            ..
        } => {
            let c = if selected {
                crate::theme::interaction()
            } else {
                Color32::from_gray(25)
            };
            painter.line_segment([xf.to_screen(*a), xf.to_screen(*b)], Stroke::new(1.5, c));
        }
        _ => draw_item(painter, xf, item, selected, mm),
    }
}

/// Footings over a plan of `level`, dashed with a light tint in the
/// accent: all of the level's while the Footing tool is on (`working`),
/// and any selected one at all times, even below the view's range.
pub fn draw_footings(
    painter: &egui::Painter,
    xf: &Xf,
    model: &creabim_core::Model,
    level: ElementId,
    working: bool,
    selection: &Selection,
) {
    let accent = accent_selected();
    let strips = creabim_core::footing::strip_outlines(model);
    for e in model.iter() {
        let ElementKind::Footing(f) = &e.kind else {
            continue;
        };
        let selected = selection.contains(e.id);
        if !(selected || working && f.plan_level(model) == level) {
            continue;
        }
        let outlines = match f.kind {
            creabim_core::FootingKind::Strip => strips.get(&e.id).cloned().unwrap_or_default(),
            creabim_core::FootingKind::Pad | creabim_core::FootingKind::Pile => {
                vec![f.pad_outline(model)]
            }
        };
        let tint = accent.gamma_multiply(if selected { 0.22 } else { 0.12 });
        let stroke = Stroke::new(if selected { 1.8 } else { 1.2 }, accent);
        for o in outlines.iter().filter(|o| o.len() > 2) {
            fill_polygon(painter, xf, o, tint);
            let mut pts: Vec<Pos2> = o.iter().map(|p| xf.to_screen(*p)).collect();
            pts.push(pts[0]);
            painter.extend(egui::Shape::dashed_line(&pts, stroke, 6.0, 4.0));
        }
    }
}

/// The selection's colour in a pane: what selected linework is drawn in.
pub fn accent_selected() -> Color32 {
    crate::theme::interaction()
}

/// How much heavier a traced mark is than the mark itself (A3-5).
pub const TRACE: f32 = 1.5;

/// The pre-selection highlight of element `id`: its linework traced and
/// its fills washed in the hover colour, over the drawing. Marks, text,
/// tags and dimensions are traced themselves, never boxed.
pub fn draw_hover(painter: &egui::Painter, xf: &Xf, items: &[PlanItem], id: ElementId, mm: f64) {
    if xf.turn != 0.0 {
        let turned: Vec<PlanItem> = items
            .iter()
            .filter(|it| it.id() == id)
            .map(|it| {
                let mut it = it.clone();
                creabim_geom::turn::turn_item_by(&mut it, xf.turn);
                it
            })
            .collect();
        return draw_hover(painter, &xf.unturned(), &turned, id, mm);
    }
    let line = Stroke::new(2.5, hoverpick::HOVER.gamma_multiply(0.75));
    let wash = hoverpick::HOVER.gamma_multiply(0.16);
    for it in items.iter().filter(|it| it.id() == id) {
        if is_mark(it) {
            trace(painter, xf, it, hoverpick::HOVER, mm);
            continue;
        }
        match it {
            PlanItem::Fill { points, .. }
            | PlanItem::Tint { points, .. }
            | PlanItem::Shade { points, .. } => {
                fill_polygon(painter, xf, points, wash);
            }
            PlanItem::Room { points, .. } => {
                fill_polygon(painter, xf, points, wash);
                let pts: Vec<Pos2> = points.iter().map(|p| xf.to_screen(*p)).collect();
                painter.add(egui::Shape::closed_line(pts, line));
            }
            PlanItem::Polygon { points, .. } => {
                let pts: Vec<Pos2> = points.iter().map(|p| xf.to_screen(*p)).collect();
                painter.add(egui::Shape::closed_line(pts, line));
            }
            PlanItem::Line { pen, a, b, .. } => {
                let (a, b) = (xf.to_screen(*a), xf.to_screen(*b));
                // guides and grid lines run far: just the part in view
                if let Some((a, b)) = match pen {
                    Pen::Guide | Pen::Grid => clip_to_rect(a, b, painter.clip_rect()),
                    _ => Some((a, b)),
                } {
                    painter.line_segment([a, b], line);
                }
            }
            PlanItem::Arc {
                center,
                radius,
                start,
                end,
                ..
            } => {
                painter.add(egui::Shape::line(
                    arc_points(xf, *center, *radius, *start, *end),
                    line,
                ));
            }
            _ => {}
        }
    }
}

/// Is `item` part of a mark drawn on paper (a view mark's bubble, wedge
/// and line, a text, tag, label or dimension), which a hover or a
/// selection traces rather than washes?
pub fn is_mark(item: &PlanItem) -> bool {
    match item {
        PlanItem::Label { .. }
        | PlanItem::Text { .. }
        | PlanItem::Dimension { .. }
        | PlanItem::Tag { .. }
        | PlanItem::Annotation { .. } => true,
        PlanItem::Line { pen, .. } | PlanItem::Arc { pen, .. } => *pen == Pen::Symbol,
        // a view mark's solid wedge
        PlanItem::Shade { rgb, .. } => rgb.iter().sum::<f32>() < 1.0,
        _ => false,
    }
}

/// Is `p` (near the circle) along the part of it an arc from `start` to
/// `end` (radians, counter-clockwise) covers, or within `tol` of its ends?
/// An open arc is picked on itself, not on the rest of its circle.
fn on_arc_span(p: DVec2, center: DVec2, radius: f64, start: f64, end: f64, tol: f64) -> bool {
    let tau = std::f64::consts::TAU;
    let sweep = end - start;
    if sweep.abs() >= tau - 1e-9 {
        return true;
    }
    let (lo, span) = if sweep >= 0.0 {
        (start, sweep)
    } else {
        (end, -sweep)
    };
    let along = ((p - center).to_angle() - lo).rem_euclid(tau);
    let slack = tol / radius.max(1e-9);
    along <= span + slack || along >= tau - slack
}

fn arc_points(xf: &Xf, center: DVec2, radius: f64, start: f64, end: f64) -> Vec<Pos2> {
    let n = creabim_geom::detail::arc_steps(end - start);
    (0..=n)
        .map(|i| {
            let t = start + (end - start) * i as f64 / n as f64;
            xf.to_screen(center + DVec2::from_angle(t) * radius)
        })
        .collect()
}

/// One mark drawn over itself in `color`, its strokes [`TRACE`] times
/// their weight: what hovering it or selecting it shows.
pub fn trace(painter: &egui::Painter, xf: &Xf, item: &PlanItem, color: Color32, mm: f64) {
    // a turned site plan: turned as it is drawn, its text upright, so the
    // trace lies on the mark instead of beside it (George: a selected
    // coordinate mark showed twice)
    if xf.turn != 0.0 {
        let mut it = item.clone();
        creabim_geom::turn::turn_item_by(&mut it, xf.turn);
        return trace(painter, &xf.unturned(), &it, color, mm);
    }
    let stroke = Stroke::new(TRACE, color);
    match item {
        PlanItem::Line { a, b, .. } => {
            painter.line_segment([xf.to_screen(*a), xf.to_screen(*b)], stroke);
        }
        PlanItem::Arc {
            center,
            radius,
            start,
            end,
            ..
        } => {
            painter.add(egui::Shape::line(
                arc_points(xf, *center, *radius, *start, *end),
                stroke,
            ));
        }
        PlanItem::Shade { points, .. } => fill_polygon(painter, xf, points, color),
        PlanItem::Label { at, text, .. } => {
            let p = xf.to_screen(*at);
            if creabim_geom::plan::is_bubble(text) {
                let r = 10.0 * creabim_geom::plan::bubble_scale(text) as f32;
                painter.circle_stroke(p, r, stroke);
            }
            crate::annotate::text(
                painter,
                p,
                text,
                12.0,
                color,
                0.0,
                paper::Anchor::Middle,
                &creabim_geom::annotation::TextLook::default(),
            );
        }
        PlanItem::Text {
            at,
            text,
            size,
            align,
            ..
        } => {
            let px = (size * mm * xf.scale as f64) as f32;
            if px >= 4.0 {
                let look = TextLook {
                    bold: true,
                    ..TextLook::default()
                };
                crate::annotate::text(
                    painter,
                    xf.to_screen(*at),
                    text,
                    px,
                    color,
                    0.0,
                    *align,
                    &look,
                );
            }
        }
        PlanItem::Dimension {
            a,
            b,
            offset,
            text,
            look,
            witness,
            breaks,
            place,
            ..
        } => {
            let d = (*a, *b, *offset, *witness, *place);
            draw_dimension_weighted(painter, xf, d, breaks, text, look, mm, color, TRACE);
        }
        PlanItem::Annotation { item, .. } => {
            crate::annotate::paint_weighted(painter, xf, item, color, mm, TRACE);
        }
        PlanItem::Tag {
            anchor,
            at,
            elbow,
            text,
            round,
            look,
            ..
        } => {
            let g = tag_geometry(*anchor, *at, *elbow, text, *round, look, mm);
            if !g.leader.is_empty() {
                let line: Vec<Pos2> = g.leader.iter().map(|p| xf.to_screen(*p)).collect();
                painter.add(egui::Shape::line(line, stroke));
                crate::annotate::paint_ends_weighted(painter, xf, &g.ends, color, TRACE);
            }
            let pts: Vec<Pos2> = g.outline.iter().map(|p| xf.to_screen(*p)).collect();
            let heavy = Stroke::new(1.2 * TRACE, color);
            if g.closed {
                painter.add(egui::Shape::closed_line(pts, heavy));
            } else if pts.len() > 1 {
                painter.add(egui::Shape::line(pts, heavy));
            }
            let px = crate::annotate::text_px(look, mm, xf);
            for (p, t) in &g.texts {
                crate::annotate::text(
                    painter,
                    xf.to_screen(*p),
                    t,
                    px,
                    color,
                    0.0,
                    paper::Anchor::Middle,
                    look,
                );
            }
        }
        _ => {}
    }
}

/// A dimension: witness lines, the line with its ticks, and its value.
#[allow(clippy::too_many_arguments)]
fn draw_dimension(
    painter: &egui::Painter,
    xf: &Xf,
    (a, b, offset, witness, place): DimSpan,
    breaks: &[[f64; 2]],
    text: &str,
    look: &TextLook,
    mm: f64,
    ink: Color32,
) {
    draw_dimension_weighted(
        painter,
        xf,
        (a, b, offset, witness, place),
        breaks,
        text,
        look,
        mm,
        ink,
        1.0,
    );
}

/// A dimension's measured ends, offset, witness points and text placing.
type DimSpan = (
    DVec2,
    DVec2,
    f64,
    Option<[DVec2; 2]>,
    creabim_geom::plan::DimPlace,
);

/// The patch of paper behind a dimension's text.
fn text_patch(
    painter: &egui::Painter,
    xf: &Xf,
    g: &creabim_geom::annotate::DimensionGeometry,
    at: DVec2,
    text: &str,
    look: &TextLook,
    mm: f64,
) {
    let pts: Vec<Pos2> = g
        .patch(at, text, look, mm)
        .iter()
        .map(|p| xf.to_screen(*p))
        .collect();
    painter.add(egui::Shape::convex_polygon(
        pts,
        Color32::WHITE,
        Stroke::NONE,
    ));
}

/// A dimension with its strokes `w` times their weight.
#[allow(clippy::too_many_arguments)]
fn draw_dimension_weighted(
    painter: &egui::Painter,
    xf: &Xf,
    (a, b, offset, witness, place): DimSpan,
    breaks: &[[f64; 2]],
    text: &str,
    look: &TextLook,
    mm: f64,
    ink: Color32,
    w: f32,
) {
    let mut g = dimension_geometry(a, b, offset, witness, look, mm).placed(&place, mm);
    g.break_line(breaks);
    for (p, q) in &g.lines {
        painter.line_segment([xf.to_screen(*p), xf.to_screen(*q)], Stroke::new(w, ink));
    }
    if g.back {
        text_patch(painter, xf, &g, g.text_at, text, look, mm);
    }
    crate::annotate::paint_ends_weighted(painter, xf, &g.ends, ink, w);
    let px = crate::annotate::text_px(look, mm, xf);
    crate::annotate::text(
        painter,
        xf.to_screen(g.text_at),
        text,
        px,
        ink,
        g.angle,
        paper::Anchor::Middle,
        look,
    );
}

/// A dimension being drawn, measuring along `axis`.
#[allow(clippy::too_many_arguments)]
fn preview_dimension(
    painter: &egui::Painter,
    xf: &Xf,
    a: DVec2,
    b: DVec2,
    axis: creabim_core::DimAxis,
    offset: f64,
    look: &TextLook,
    mm: f64,
    accent: Color32,
) {
    let Some((b2, witness)) = annotate::squared(axis, a, b) else {
        return;
    };
    let text = annotate::dimension_text(&crate::units::get(), a, b2);
    draw_dimension(
        painter,
        xf,
        (a, b2, offset, witness, Default::default()),
        &[],
        &text,
        look,
        mm,
        accent,
    );
}

/// The point a dimension click lands on, what it attaches to, and the snap
/// that found it. Wall corners and door or window edges come first, since
/// those keep the most useful attachment; then any snap in the pane's
/// drawing: corners, edges and centres of masses, slabs, columns, beams,
/// sketches, and grid and level lines. A point on an element follows it.
fn dim_snap(
    doc: &Document,
    view: &View,
    kind: PaneKind,
    snapper: Option<&Snapper>,
    cfg: &snaps::SnapSettings,
    xf: &Xf,
    cursor: Pos2,
) -> (HostPoint, DVec2, Option<SnapKind>) {
    let (hp, at, k, _) = dim_snap_guided(doc, view, kind, snapper, cfg, xf, cursor, &[], None, &[]);
    (hp, at, k)
}

/// The line offset of a dimension from `a` to `b` measuring along `axis`
/// whose line goes through `at`.
fn dim_offset(axis: creabim_core::DimAxis, a: DVec2, b: DVec2, at: DVec2) -> f64 {
    let u = axis.direction(a, b).unwrap_or((b - a).normalize_or_zero());
    (at - a).dot(u.perp())
}

/// [`dim_snap`] with temporary guides too: where they cross each other
/// and the drawing's edges. Also returns the guides the point is on.
#[allow(clippy::too_many_arguments)]
fn dim_snap_guided(
    doc: &Document,
    view: &View,
    kind: PaneKind,
    snapper: Option<&Snapper>,
    cfg: &snaps::SnapSettings,
    xf: &Xf,
    cursor: Pos2,
    guides: &[snaps::TempGuide],
    from: Option<DVec3>,
    track: &[(DVec3, snaps::Through)],
) -> (HostPoint, DVec2, Option<SnapKind>, Vec<usize>) {
    let model = doc.model();
    let p = xf.to_world(cursor);
    let tol = 10.0 / xf.scale as f64;
    let mut best: Option<(f64, ElementId, DVec2)> = None;
    let mut consider = |host: ElementId, q: DVec2| {
        let d = q.distance(p);
        if d < tol && best.is_none_or(|(bd, ..)| d < bd) {
            best = Some((d, host, q));
        }
    };
    if let (PaneKind::Plan { level }, true) = (kind, cfg.allows(SnapKind::Endpoint)) {
        let joins = creabim_core::wall_joins(model);
        for e in model.iter() {
            let ElementKind::Wall(w) = &e.kind else {
                continue;
            };
            if w.level != level {
                continue;
            }
            let ends = joins.get(&e.id).cloned().unwrap_or_default();
            for q in ends.footprint(w) {
                consider(e.id, q);
            }
            for q in [w.start, w.end] {
                consider(e.id, q);
            }
            let (d, n, t) = (w.direction(), w.direction().perp(), w.thickness / 2.0);
            for oid in model.dependents(e.id) {
                let Some(ElementKind::Opening(o)) = model.get(oid).map(|e| &e.kind) else {
                    continue;
                };
                for u in [o.offset, o.offset + o.width] {
                    for s in [-t, t] {
                        consider(
                            oid,
                            if w.is_arc() {
                                w.place(u, s)
                            } else {
                                w.start + d * u + n * s
                            },
                        );
                    }
                }
            }
        }
        // the ends of a stair's nosings: a dimension to them follows the
        // steps (George 2026-11-24)
        for e in model.iter() {
            let ElementKind::Stair(s) = &e.kind else {
                continue;
            };
            if s.level != level {
                continue;
            }
            for [a, b] in s.nosing_lines(s.rise(model)) {
                consider(e.id, a);
                consider(e.id, b);
            }
        }
    }
    // the centre of a penetration taken over into the plan: a dimension
    // to it is kept on its pipe and follows it (George 2026-11-25)
    if cfg.allows(SnapKind::Endpoint) {
        for (pipe, q) in creabim_geom::tradepen::centres(model, view) {
            consider(pipe, q);
        }
    }
    let project = |q: DVec3| Some(xf.to_screen(q.truncate()));
    let hit = snapper.and_then(|s| {
        // from the point clicked last, as the drawing tools snap from
        // theirs: on its axes, square to it, lined up with the points
        // picked (A7-11)
        s.snap_guided(
            cfg,
            cursor,
            &project,
            from,
            track,
            guides,
            Some(p.extend(0.0)),
        )
    });
    let (host, at, kind, used) = match (best, hit) {
        // a nearer corner of something else beats the wall's
        (Some((d, host, q)), h)
            if h.as_ref().is_none_or(|h| {
                !h.snap.kind.is_point() || h.snap.p.truncate().distance(p) >= d
            }) =>
        {
            (Some(host), q, Some(SnapKind::Endpoint), vec![])
        }
        (_, Some(h)) => (
            h.snap.host,
            h.snap.p.truncate(),
            Some(h.snap.kind),
            h.guides,
        ),
        (_, None) => (None, p, None, vec![]),
    };
    (annotate::attach(model, view, host, at), at, kind, used)
}

/// Keep a temporary guide line as a guide element: in a plan on its
/// level, in a section on the section's plane.
fn keep_guide(
    doc: &mut Document,
    kind: PaneKind,
    guide: Option<snaps::TempGuide>,
) -> Result<String, creabim_core::ModelError> {
    let Some(g) = guide else {
        return Ok("Point at a guide line first, then press K to keep it.".into());
    };
    let snaps::GuideShape::Line { p, d } = g.shape else {
        return Ok("Only straight guide lines can be kept; circles stay temporary.".into());
    };
    let (level, a, b) = match kind {
        PaneKind::Plan { level } => {
            let z = doc.model().level(level).map_or(0.0, |l| l.elevation);
            (Some(level), p.extend(z), (p + d).extend(z))
        }
        PaneKind::Section { start, end } => {
            let space = Space::Section { start, end };
            (
                None,
                pane_to_model(space, p, 0.0),
                pane_to_model(space, p + d, 0.0),
            )
        }
        _ => return Ok(String::new()),
    };
    let e = Element::new(
        format!("Guide ({})", g.kind.label().to_lowercase()),
        ElementKind::Guide(creabim_core::Guide { level, a, b }),
    );
    doc.commit(Transaction::new("Keep guide line").insert(e))?;
    Ok(format!(
        "Kept the {} guide line. It stays until you delete it.",
        g.kind.label().to_lowercase()
    ))
}

/// A click with the Dimension tool: first point, second point, then where
/// the line goes. Continuous: then each click adds the next on that line.
/// The line snaps onto another dimension's line within `tol`, and to the
/// spacing steps (MU23 board).
#[allow(clippy::too_many_arguments)]
fn dimension_tool(
    doc: &mut Document,
    view: ElementId,
    hit: (HostPoint, DVec2),
    raw: DVec2,
    axis: creabim_core::DimAxis,
    state: &mut PlanState,
    selection: &mut Selection,
    others: &[(DVec2, DVec2, f64)],
    tol: f64,
) -> Result<(), creabim_core::ModelError> {
    // a chain (PilonDesigner's reťazová kóta): each click adds a point to
    // the one dimension, on its line
    if let (Some(id), 1) = (state.chain_dim, state.dim.len()) {
        if let Some(before) = doc.model().get(id).cloned() {
            let ElementKind::Dimension(d) = before.kind.clone() else {
                state.cancel();
                return Ok(());
            };
            let d = &d;
            let v = match doc.model().get(view).map(|e| &e.kind) {
                Some(ElementKind::View(v)) => Some(v.clone()),
                _ => None,
            };
            // the chain's line, to find a point by its tick on it
            let line = v.as_ref().and_then(|v| {
                let pa = annotate::resolve(doc.model(), v, &d.a)?;
                let pb = annotate::resolve(doc.model(), v, &d.b)?;
                let u = d
                    .axis
                    .direction(pa, pb)
                    .unwrap_or((pb - pa).normalize_or_zero());
                Some((pa + u.perp() * d.offset, u))
            });
            let reach = tol.max(1e-3);
            let near = |p: &HostPoint| {
                v.as_ref()
                    .and_then(|v| annotate::resolve(doc.model(), v, p))
                    .is_some_and(|q| {
                        q.distance(hit.1) < reach
                            || line.is_some_and(|(o, u)| {
                                (o + u * (q - o).dot(u)).distance(raw) < reach
                            })
                    })
            };
            // a click on one of its points takes it out again
            if let Some(i) = d.points().position(near) {
                let Some(fewer) = v
                    .as_ref()
                    .and_then(|v| annotate::without_point(doc.model(), v, d, i))
                else {
                    state.status =
                        Some("A dimension needs two points: delete it to remove it.".into());
                    return Ok(());
                };
                let mut after = before.clone();
                after.kind = ElementKind::Dimension(fewer);
                selection.only(id);
                return doc.commit(
                    Transaction::new("Remove point from dimension").replace(before, after),
                );
            }
            let mut after = before.clone();
            if let ElementKind::Dimension(d) = &mut after.kind {
                d.mids.push(hit.0);
                // a held spacing is for two points only
                d.held = None;
                // on the walls its points stand on, to follow them
                if let Some(v) = &v {
                    *d = annotate::rehosted(doc.model(), v, d);
                }
            }
            selection.only(id);
            state.dim = vec![hit];
            return doc.commit(Transaction::new("Add to dimension chain").replace(before, after));
        }
        state.cancel();
    }
    match state.dim.len() {
        0 => {
            state.dim.push(hit);
            Ok(())
        }
        1 => {
            if hit.1.distance(state.dim[0].1) > 1e-3 {
                state.dim.push(hit);
            }
            Ok(())
        }
        _ => {
            let (a, pa) = state.dim[0];
            let (b, pb) = state.dim[1];
            state.dim.clear();
            // a horizontal or vertical one needs its points apart that way
            let axis = if axis.direction(pa, pb).is_some() {
                axis
            } else {
                creabim_core::DimAxis::Aligned
            };
            let mut offset = dim_offset(axis, pa, pb, raw);
            let u = axis
                .direction(pa, pb)
                .unwrap_or((pb - pa).normalize_or_zero());
            let n = u.perp();
            // onto another dimension's line, parallel and near (MU23)
            let mine = pa.dot(n) + offset;
            let mut aligned = false;
            for (oa, ob, oo) in others {
                let ou = (*ob - *oa).normalize_or_zero();
                if ou.perp_dot(u).abs() > 1e-3 {
                    continue;
                }
                let theirs = oa.dot(n) + *oo * ou.perp().dot(n);
                if (theirs - mine).abs() < tol {
                    offset = theirs - pa.dot(n);
                    aligned = true;
                    break;
                }
            }
            // else on spacing steps from what it measures
            if !aligned && state.dim_step_mm > 0.0 {
                let scale = match doc.model().get(view).map(|e| &e.kind) {
                    Some(ElementKind::View(v)) => v.scale,
                    _ => 50.0,
                };
                let step = state.dim_step_mm / 1000.0 * scale;
                offset = (offset / step).round() * step;
                if offset.abs() < 1e-9 {
                    offset = step.copysign(dim_offset(axis, pa, pb, raw));
                }
            }
            let mut d = Dimension::linear(view, a, b, offset);
            d.axis = axis;
            d.short = state.dim_short;
            // on the walls its points stand on, to follow them
            if let Some(ElementKind::View(v)) = doc.model().get(view).map(|e| &e.kind) {
                d = annotate::rehosted(doc.model(), v, &d);
            }
            let e = state
                .anno
                .styled(Element::new("Dimension", ElementKind::Dimension(d)));
            selection.only(e.id);
            if state.dim_chain {
                // the chain goes on from the second point, on this line
                state.chain_line = Some((axis, pa + n * offset));
                state.chain_dim = Some(e.id);
                state.dim = vec![(b, pb)];
                state.status = Some(
                    "Chain: click the next point to add it to this dimension line; Esc or right-click ends the chain.".into(),
                );
            }
            doc.commit(Transaction::new("Add dimension").insert(e))
        }
    }
}

/// A click with the Tag tool: pick what to tag, then where the tag goes.
fn tag_tool(
    doc: &mut Document,
    view: ElementId,
    v: &Option<View>,
    picked: Option<ElementId>,
    raw: DVec2,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), creabim_core::ModelError> {
    let Some(v) = v else { return Ok(()) };
    match state.tag_host.take() {
        None => {
            let taggable = picked.filter(|id| is_taggable(doc.model(), *id));
            if picked.is_some() && taggable.is_none() {
                state.status = Some(
                    "That can't take a tag: pick an element of the building, not an annotation or a grid line."
                        .into(),
                );
            }
            state.tag_host = taggable;
            state.tag_at = raw;
            Ok(())
        }
        Some(host) => {
            let (Some(proj), Some(c)) = (
                annotate::Projector::of(doc.model(), v),
                annotate::centre(doc.model(), host),
            ) else {
                return Ok(());
            };
            let t = new_tag(doc.model(), view, host, proj.project(c), raw, state);
            let e = state.anno.styled(Element::new(
                if t.material { "Material tag" } else { "Tag" },
                ElementKind::Tag(t),
            ));
            selection.only(e.id);
            doc.commit(Transaction::new("Add tag").insert(e))
        }
    }
}

/// The tag the Tag tool puts on `host`, whose centre is at `centre` in
/// the drawing, at `at`: showing what its options pick of what the host
/// has, its leader to where a long host was clicked.
fn new_tag(
    model: &creabim_core::Model,
    view: ElementId,
    host: ElementId,
    centre: DVec2,
    at: DVec2,
    state: &PlanState,
) -> Tag {
    use creabim_core::tagfield::TagField;
    let mut t = Tag::new(view, host, at - centre);
    t.material = state.anno.tag_material;
    let room = matches!(model.get(host).map(|e| &e.kind), Some(ElementKind::Room(_)));
    if !t.material && !room && !state.anno.tag_fields.is_empty() {
        let has = creabim_geom::tagfields::available(model, host);
        t.shows = state
            .anno
            .tag_fields
            .iter()
            .copied()
            // (the ID shows once it is given)
            .filter(|f| *f == TagField::Mark || has.iter().any(|(h, _)| h == f))
            .collect();
    }
    let kind = model.get(host).map(|e| &e.kind);
    if matches!(
        kind,
        Some(
            ElementKind::Pipe(_)
                | ElementKind::Flashing(_)
                | ElementKind::Soffit(_)
                | ElementKind::RetainingWall(_)
                | ElementKind::Fence(_)
                | ElementKind::Site(_)
        )
    ) || matches!(kind, Some(ElementKind::Footing(f)) if f.kind == creabim_core::FootingKind::Strip)
    {
        t.end = Some(state.tag_at - centre);
        t.placed = true;
    }
    t
}

/// Can the Tag tool tag element `id`? Everything built can (George
/// 2026-12-25); views, annotation and the like can't, nor a void.
pub fn is_taggable(model: &creabim_core::Model, id: ElementId) -> bool {
    (matches!(
        model.get(id).map(|e| &e.kind),
        Some(
            ElementKind::Opening(_)
                | ElementKind::Wall(_)
                | ElementKind::Slab(_)
                | ElementKind::FreeMesh(_)
                | ElementKind::Roof(_)
                | ElementKind::Column(_)
                | ElementKind::Beam(_)
                | ElementKind::Stair(_)
                | ElementKind::Railing(_)
                | ElementKind::Object(_)
                | ElementKind::Room(_)
                | ElementKind::Ceiling(_)
                | ElementKind::Footing(_)
                | ElementKind::Site(_)
                | ElementKind::Pipe(_)
                | ElementKind::Valve(_)
                | ElementKind::Flashing(_)
                | ElementKind::Soffit(_)
                | ElementKind::RoofWindow(_)
                | ElementKind::Dormer(_)
                | ElementKind::Lift(_)
                | ElementKind::Escalator(_)
                | ElementKind::RetainingWall(_)
                | ElementKind::Fence(_)
                | ElementKind::Shaft(_)
        )
    ) || matches!(model.get(id).map(|e| &e.kind), Some(ElementKind::Part(p)) if !p.void))
        && annotate::centre(model, id).is_some()
}

/// Tag every services fixture (electrical, lighting, plumbing, heating and
/// ventilation) on a plan's level that has no tag there yet, with its
/// type's mark: in front of what stands against a wall, beside what stands
/// free or hangs from the ceiling. Furniture and sanitary ware are left
/// for the Tag tool, so a furnished plan doesn't drown in tags.
/// Returns how many were added.
pub fn tag_fixtures(
    doc: &mut Document,
    view: ElementId,
) -> Result<usize, creabim_core::ModelError> {
    let model = doc.model();
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return Ok(0);
    };
    let ViewKind::Plan { level, .. } = v.kind else {
        return Ok(0);
    };
    let tagged: Vec<ElementId> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Tag(t) if t.view == view && !t.ufh => Some(t.host),
            _ => None,
        })
        .collect();
    let scale = v.scale / 100.0;
    let mut tx = Transaction::new("Tag fixtures");
    let mut n = 0;
    for e in model.iter() {
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        if o.level != level || tagged.contains(&e.id) {
            continue;
        }
        let Some(t) = creabim_core::objects::type_of(model, e) else {
            continue;
        };
        if !t.category.is_services() {
            continue;
        }
        let offset = match t.mount {
            creabim_core::objects::Mount::Wall => o.facing() * (t.size().y / 2.0 + 0.45 * scale),
            _ => {
                DVec2::new(1.0, 1.0).normalize()
                    * (t.size().truncate().length() / 2.0 + 0.3 * scale)
            }
        };
        tx = tx.insert(Element::new(
            "Tag",
            ElementKind::Tag(Tag::new(view, e.id, offset)),
        ));
        n += 1;
    }
    if n > 0 {
        doc.commit(tx)?;
    }
    Ok(n)
}

/// Tag every door and window in a view that has no tag there yet, just
/// outside its wall. Returns how many were added.
pub fn tag_openings(
    doc: &mut Document,
    view: ElementId,
) -> Result<usize, creabim_core::ModelError> {
    let tags = opening_tags(doc.model(), view, None);
    let n = tags.len();
    let mut tx = Transaction::new("Tag doors and windows");
    for t in tags {
        tx = tx.insert(t);
    }
    doc.commit(tx)?;
    Ok(n)
}

/// Tags for the doors and windows in `view` that have none there (only
/// those in `only` when given), each outside its wall.
pub fn opening_tags(
    model: &creabim_core::Model,
    view: ElementId,
    only: Option<&[ElementId]>,
) -> Vec<Element> {
    let mut out = vec![];
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return out;
    };
    let level = match v.kind {
        ViewKind::Plan { level, .. } => Some(level),
        _ => None,
    };
    let Some(proj) = annotate::Projector::of(model, v) else {
        return out;
    };
    let tagged: Vec<ElementId> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Tag(t) if t.view == view && !t.ufh => Some(t.host),
            _ => None,
        })
        .collect();
    // nothing of this view to tag: done, before the view is drawn (each
    // door or window placed ran this for every plan, ~250 ms a click and
    // on every move of its ghost; George 2026-11-22)
    let todo = model.iter().any(|e| {
        let ElementKind::Opening(o) = &e.kind else {
            return false;
        };
        !tagged.contains(&e.id)
            && !only.is_some_and(|o| !o.contains(&e.id))
            && matches!(model.get(o.host).map(|h| &h.kind),
                Some(ElementKind::Wall(w)) if level.is_none_or(|l| l == w.level))
    });
    if !todo {
        return out;
    }
    // the drawing's middle, to tell outside from inside: in a plan the
    // middle of its level's walls, else of the view's drawing
    let walls_box = level.and_then(|l| {
        let pts: Vec<DVec2> = model
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Wall(w) if w.level == l => Some([w.start, w.end]),
                _ => None,
            })
            .flatten()
            .collect();
        let first = *pts.first()?;
        let (lo, hi) = pts
            .iter()
            .fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let z = model.level(l).map_or(0.0, |l| l.elevation);
        Some(proj.project(((lo + hi) / 2.0).extend(z)))
    });
    let middle = walls_box.unwrap_or_else(|| {
        creabim_geom::section::view_drawing(model, view)
            .and_then(|d| d.bounds())
            .map_or(DVec2::ZERO, |(lo, hi)| (lo + hi) / 2.0)
    });
    let scale = v.scale / 100.0;
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        if tagged.contains(&e.id) || only.is_some_and(|o| !o.contains(&e.id)) {
            continue;
        }
        let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
            continue;
        };
        if level.is_some_and(|l| l != w.level) {
            continue;
        }
        let Some(c) = annotate::centre(model, e.id) else {
            continue;
        };
        let anchor = proj.project(c);
        let offset = match level {
            Some(_) => {
                let n = w.direction().perp();
                let out = if (anchor - middle).dot(n) > 0.0 {
                    n
                } else {
                    -n
                };
                // a door's leader carries its clear passage, and its
                // mark stands on the side its leaf swings to
                let door = o.kind == creabim_core::OpeningKind::Door;
                let out = match (door, o.faces_left(w)) {
                    (true, true) => n,
                    (true, false) => -n,
                    _ => out,
                };
                let far = if door { 1.6 } else { 0.9 };
                out * far * scale
            }
            // in sections and 3D views, above the opening
            None => DVec2::new(0.0, (o.height / 2.0 + 0.5) * scale.max(0.5)),
        };
        out.push(Element::new(
            "Tag",
            ElementKind::Tag(Tag::new(view, e.id, offset)),
        ));
    }
    out
}

/// Tags for new doors and windows `ids` in every plan of their level, as
/// they are placed (as PilonDesigner labels them at once).
pub fn tags_on_placement(model: &creabim_core::Model, ids: &[ElementId]) -> Vec<Element> {
    let plans: Vec<ElementId> = model
        .iter()
        .filter(
            |e| matches!(&e.kind, ElementKind::View(v) if matches!(v.kind, ViewKind::Plan { .. })),
        )
        .map(|e| e.id)
        .collect();
    plans
        .into_iter()
        .flat_map(|v| opening_tags(model, v, Some(ids)))
        .collect()
}

/// A roof timber's or steel member's tags in each plan of its level: its
/// position mark in a circle to one side, a beam's underside in a box
/// (`S.H.=+3,680`) to the other (George's sample krov 2026-11-26). Both
/// are ordinary tags: dragged, their leaders stay on the member.
pub fn framing_tags(model: &creabim_core::Model, ids: &[ElementId]) -> Vec<Element> {
    use creabim_core::Tag;
    let mut out = vec![];
    for id in ids {
        let Some(e) = model.get(*id) else { continue };
        if creabim_core::framing::of(e).is_none() {
            continue;
        }
        let (level, across, beam) = match &e.kind {
            // the underside only by a level member: on a sloped one
            // (a rafter) it says nothing (George 2026-11-26)
            ElementKind::Beam(b) => (
                b.level,
                (b.end - b.start).normalize_or(DVec2::X).perp(),
                (b.rise[1] - b.rise[0]).abs() < 1e-6,
            ),
            ElementKind::Column(c) => (c.level, DVec2::new(-0.7, 0.7), false),
            _ => continue,
        };
        // the plans of its level, not a roof plan seen from above (no
        // members on the architect's drawing); only the structural ones
        // when the level has one
        let plans: Vec<&Element> = model
            .iter()
            .filter(|v| match &v.kind {
                ElementKind::View(view) => {
                    matches!(view.kind, ViewKind::Plan { level: l, .. } if l == level)
                        && view.graphics.range.is_storey()
                }
                _ => false,
            })
            .collect();
        // and the roof framing drawing of its level, as it marks them
        // (George 2026-12-06)
        for v in model.iter() {
            if let ElementKind::View(view) = &v.kind {
                if creabim_geom::krovplan::is_roof_framing(view)
                    && matches!(view.kind, ViewKind::Plan { level: l, .. } if l == level)
                {
                    out.extend(creabim_geom::krovplan::new_member_tags(
                        model,
                        v.id,
                        view,
                        &[*id],
                    ));
                }
            }
        }
        let structural = plans
            .iter()
            .any(|v| matches!(&v.kind, ElementKind::View(view) if view.structural));
        for v in plans {
            let ElementKind::View(view) = &v.kind else {
                continue;
            };
            if structural && !view.structural {
                continue;
            }
            // 7 mm on paper off the member's middle
            let reach = 0.007 * view.scale;
            let mut t = Tag::new(v.id, *id, across * reach);
            t.placed = true;
            out.push(Element::new("Tag", ElementKind::Tag(t)));
            if beam {
                let mut t = Tag::new(v.id, *id, -across * reach);
                t.underside = true;
                t.placed = true;
                out.push(Element::new("Tag", ElementKind::Tag(t)));
            }
        }
    }
    out
}

/// `model` with every door and window tagged in every plan: what a new
/// project starts with.
pub fn with_opening_tags(model: creabim_core::Model) -> creabim_core::Model {
    let ids: Vec<ElementId> = model
        .iter()
        .filter(|e| matches!(&e.kind, ElementKind::Opening(o) if o.is_joinery()))
        .map(|e| e.id)
        .collect();
    let tags = tags_on_placement(&model, &ids);
    let mut m = model;
    let mut tx = Transaction::new("Tag doors and windows");
    for t in tags {
        tx = tx.insert(t);
    }
    let _ = tx.apply(&mut m);
    m
}

/// A dimension's number being typed over (a double-click on it): the
/// element at the stretch's end then moves to make it true.
#[derive(Clone, Debug)]
pub struct DimEdit {
    pub view: ElementId,
    pub id: ElementId,
    /// Which stretch of a chain.
    pub stretch: usize,
    /// Where the number stands in the drawing.
    pub at: DVec2,
    pub text: String,
    /// What was selected: of the two ends, that one moves.
    pub prefer: Vec<ElementId>,
    /// The field has yet to take the keyboard.
    pub fresh: bool,
}

/// A double-click on a linear dimension's number in the Select tool opens
/// it for typing; Enter moves what it measures (PilonDesigner's riadiaca
/// kóta), Esc or a click elsewhere leaves it. Returns `Some` while the
/// frame's input is its own.
#[allow(clippy::too_many_arguments)]
fn edit_dimension_value(
    ui: &egui::Ui,
    doc: &mut Document,
    view: ElementId,
    drawing: &Drawing,
    xf: &Xf,
    response: &egui::Response,
    state: &mut PlanState,
    mm: f64,
) -> Option<Option<String>> {
    if state.dim_edit.is_none() && response.double_clicked() {
        let w = xf.to_world(response.interact_pointer_pos()?);
        let mut nth: HashMap<ElementId, usize> = Default::default();
        let found = drawing.items.iter().find_map(|it| {
            let PlanItem::Dimension {
                id,
                a,
                b,
                offset,
                text,
                look,
                witness,
                place,
                ..
            } = it
            else {
                return None;
            };
            let k = nth.entry(*id).or_default();
            let i = *k;
            *k += 1;
            let linear = matches!(
                &doc.model().get(*id)?.kind,
                ElementKind::Dimension(d)
                    if d.view == view && d.kind == creabim_core::DimensionKind::Linear
            );
            if !linear {
                return None;
            }
            let g = dimension_geometry(*a, *b, *offset, *witness, look, mm).placed(place, mm);
            let q = g.patch(g.text_at, text, look, mm);
            let inside = (0..4).all(|j| (q[(j + 1) % 4] - q[j]).perp_dot(w - q[j]) >= 0.0);
            inside.then(|| (*id, i, g.text_at, text.clone()))
        });
        // an angle's number (George 2026-12-07): typing it turns an arm
        let found = found.or_else(|| {
            if !matches!(
                doc.model().get(view).map(|e| &e.kind),
                Some(ElementKind::View(v)) if matches!(v.kind, creabim_core::ViewKind::Plan { .. })
            ) {
                return None;
            }
            drawing.items.iter().find_map(|it| {
                let PlanItem::Annotation { id, item } = it else {
                    return None;
                };
                let angular = matches!(
                    &doc.model().get(*id)?.kind,
                    ElementKind::Dimension(d)
                        if d.view == view && d.kind == creabim_core::DimensionKind::Angular
                );
                if !angular {
                    return None;
                }
                let t = item.marks(mm).texts.into_iter().next()?;
                let along = DVec2::from_angle(t.angle);
                let half_w = item.look.width(&t.text) * mm / 2.0 + mm;
                let half_h = item.look.size * mm / 2.0 + mm;
                let d = w - t.at;
                (d.dot(along).abs() <= half_w && d.dot(along.perp()).abs() <= half_h)
                    .then(|| (*id, 0, t.at, t.text.clone()))
            })
        });
        let (id, stretch, at, text) = found?;
        let angle = matches!(
            doc.model().get(id).map(|e| &e.kind),
            Some(ElementKind::Dimension(d)) if d.kind == creabim_core::DimensionKind::Angular
        );
        let text = if angle {
            text.trim_end_matches('°').to_string()
        } else {
            text
        };
        state.dim_edit = Some(DimEdit {
            view,
            id,
            stretch,
            at,
            text: text.replace(['\u{a0}', ' '], ""),
            prefer: state.dim_edit_prefer.clone(),
            fresh: true,
        });
        state.status = Some(if angle {
            "Type the angle in degrees, then Enter: the arm on the selected element (else the second arm) turns about the vertex. Esc leaves it.".into()
        } else {
            "Type the distance, then Enter: the element at the end of the stretch moves. Esc leaves it.".into()
        });
        return Some(None);
    }
    let edit = state.dim_edit.as_mut().filter(|e| e.view == view)?;
    let pos = xf.to_screen(edit.at);
    let mut done = None;
    egui::Area::new(egui::Id::new(("dim_edit", view)))
        .order(egui::Order::Foreground)
        .fixed_pos(pos - Vec2::new(40.0, 12.0))
        .show(ui.ctx(), |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut edit.text).desired_width(80.0));
            if edit.fresh {
                r.request_focus();
                // all of it selected, so the number typed replaces it
                let mut state = egui::TextEdit::load_state(ui.ctx(), r.id).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(edit.text.chars().count()),
                    )));
                state.store(ui.ctx(), r.id);
                edit.fresh = false;
            } else if r.lost_focus() {
                done = Some(ui.input(|i| i.key_pressed(egui::Key::Enter)));
            }
        });
    let enter = done?;
    let edit = state.dim_edit.take()?;
    if !enter {
        state.status = Some("The dimension is left as it was.".into());
        return Some(None);
    }
    let angle = matches!(
        doc.model().get(edit.id).map(|e| &e.kind),
        Some(ElementKind::Dimension(d)) if d.kind == creabim_core::DimensionKind::Angular
    );
    let value = if angle {
        crate::tempdims::parse_angle(&edit.text)
    } else {
        crate::units::parse(&edit.text)
    };
    let Some(value) = value else {
        state.status = Some(if angle {
            "That doesn't read as an angle.".into()
        } else {
            "That is not a distance.".into()
        });
        return Some(None);
    };
    let tx = match (
        doc.model().get(edit.id).map(|e| &e.kind),
        doc.model().get(view).map(|e| &e.kind),
    ) {
        (Some(ElementKind::Dimension(d)), Some(ElementKind::View(v))) if angle => {
            annotate::angle_driven(doc.model(), v, d, value, &edit.prefer)
        }
        (Some(ElementKind::Dimension(d)), Some(ElementKind::View(v))) => {
            annotate::driven(doc.model(), v, d, edit.stretch, value, &edit.prefer)
        }
        _ => return Some(None),
    };
    match tx {
        Ok(tx) => {
            if let Err(e) = doc.commit(tx) {
                return Some(Some(e.to_string()));
            }
            state.status = Some(if angle {
                "Turned to the typed angle. Ctrl+Z to undo.".into()
            } else {
                "Moved to the typed distance. Ctrl+Z to undo.".into()
            });
        }
        Err(e) => state.status = Some(e),
    }
    Some(None)
}

/// The boxes of the pipes' size labels and the fixtures' and devices'
/// marks (S 16x2, WC, U), each with a little paper round it.
fn mark_boxes(model: &creabim_core::Model, items: &[PlanItem], mm: f64) -> Vec<(DVec2, DVec2)> {
    // a section mark's text (3-3') too: it is dragged on its own, the
    // section stays (George 2026-12-09)
    let pad = DVec2::splat(mm * 0.8);
    let sections = creabim_geom::markers::section_texts(model, items)
        .into_iter()
        .map(|(_, _, lo, hi)| (lo - pad, hi + pad));
    // a truss's reactions, line by line (George 2026-12-12)
    let reactions: Vec<(DVec2, DVec2)> = creabim_geom::statics::reaction_labels(model, items)
        .into_iter()
        .flat_map(|(_, _, p)| p)
        .map(|q| {
            let lo = q.iter().copied().fold(q[0], DVec2::min);
            let hi = q.iter().copied().fold(q[0], DVec2::max);
            (lo, hi)
        })
        .collect();
    items
        .iter()
        .filter_map(|it| match it {
            PlanItem::Annotation { id, item }
                if matches!(
                    model.get(*id).map(|e| &e.kind),
                    Some(ElementKind::Pipe(_) | ElementKind::Object(_) | ElementKind::Room(_))
                ) =>
            {
                let pts = item.extent();
                let first = *pts.first()?;
                let (lo, hi) = pts
                    .iter()
                    .fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
                let pad = DVec2::splat(mm * 0.5);
                Some((lo - pad, hi + pad))
            }
            // a column's position mark (S1) in a structural plan
            PlanItem::Text { id, at, .. } if column_mark(model, *id) => {
                let pad = DVec2::splat(mm * 4.0);
                Some((*at - pad, *at + pad))
            }
            // a stack's mark (V1, K1, D1), a VZT position's or a
            // sheet-metal item's bubble: its circle (George 2026-11-30)
            PlanItem::Tag { id, at, .. } if bubble_mark(model, *id) => {
                let pad = DVec2::splat(mm * 3.0);
                Some((*at - pad, *at + pad))
            }
            _ => None,
        })
        .chain(sections)
        .chain(reactions)
        .collect()
}

/// Is `id` what a bubble mark with a leader marks, whose bubble is
/// dragged on its own and the leader stays on it: a riser's stack, a
/// VZT device, a sheet-metal item?
fn bubble_mark(model: &creabim_core::Model, id: ElementId) -> bool {
    match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Pipe(_) | ElementKind::Valve(_) | ElementKind::Flashing(_)) => true,
        // an elevation's own: the number of a surface finish
        Some(ElementKind::View(v)) => creabim_geom::finishlegend::is_elevation(v),
        _ => false,
    }
}

/// Is `id` a column, or a lintel, whose texts in a plan are its position
/// mark (S1, P1 over SH=…)?
fn column_mark(model: &creabim_core::Model, id: ElementId) -> bool {
    match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Column(_)) => true,
        Some(ElementKind::Beam(b)) => b.lintel.is_some(),
        _ => false,
    }
}

/// A pipe's size label, a fixture's or device's mark or a tiling's
/// mark at `w`.
fn on_mark(model: &creabim_core::Model, items: &[PlanItem], w: DVec2, mm: f64) -> bool {
    // a downpipe's mark "D3-110" in a ZTI plan (George 2026-12-13)
    if creabim_geom::rainplan::label_hit(model, items, w, mm).is_some() {
        return true;
    }
    // a truss's reactions (George 2026-12-12)
    if creabim_geom::statics::reaction_labels(model, items)
        .iter()
        .any(|(_, _, p)| creabim_geom::statics::in_patches(p, w, mm * 0.5))
    {
        return true;
    }
    let pad = DVec2::splat(mm * 0.8);
    if creabim_geom::markers::section_texts(model, items)
        .iter()
        .any(|(_, _, lo, hi)| w.cmpge(*lo - pad).all() && w.cmple(*hi + pad).all())
    {
        return true;
    }
    items.iter().any(|it| match it {
        PlanItem::Annotation { id, item }
            if matches!(
                model.get(*id).map(|e| &e.kind),
                Some(ElementKind::Pipe(_) | ElementKind::Object(_) | ElementKind::Room(_))
            ) =>
        {
            let pts = item.extent();
            let Some(first) = pts.first().copied() else {
                return false;
            };
            let (lo, hi) = pts
                .iter()
                .fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            let pad = DVec2::splat(mm * 0.5);
            w.cmpge(lo - pad).all() && w.cmple(hi + pad).all()
        }
        PlanItem::Text { id, at, .. } if column_mark(model, *id) => at.distance(w) < 4.0 * mm,
        // a sheet-metal item's mark bubble (K-2), a stack's (V1, K1) and
        // a VZT position's
        PlanItem::Tag { id, at, .. } if bubble_mark(model, *id) => at.distance(w) < 3.0 * mm,
        _ => false,
    })
}

/// Drag a tag (moves it) or a dimension (moves its line) in the Select
/// tool. Returns `Some` while a drag is in progress.
#[allow(clippy::too_many_arguments)]
fn drag_annotation(
    doc: &mut Document,
    view: ElementId,
    drawing: &Drawing,
    xf: &Xf,
    response: &egui::Response,
    state: &mut PlanState,
    selection: &mut Selection,
    mm: f64,
) -> Option<Option<String>> {
    if let Some(r) = drag_witness(doc, view, xf, response, state, selection) {
        return Some(r);
    }
    // a surface finish's number in an elevation (George 2026-12-24)
    if let Some(r) = drag_finish_mark(doc, view, drawing, xf, response, state, selection, mm) {
        return Some(r);
    }
    // a drain fitting's label (George 2026-12-09)
    if let Some(r) = drag_fitting_label(doc, view, drawing, xf, response, state, selection, mm) {
        return Some(r);
    }
    // the labels of the water axonometry and the drain sections
    if creabim_geom::labels::movable(doc.model(), view) {
        return drag_drawn_label(doc, view, drawing, xf, response, state, selection);
    }
    // a truss's reactions in the roof framing drawing (George 2026-12-12)
    drag_reaction_label(doc, view, drawing, xf, response, state, selection, mm);
    if state.fitting_drag {
        if let Some(r) = drag_fitting_label(doc, view, drawing, xf, response, state, selection, mm)
        {
            return Some(r);
        }
    }
    // a section mark's text (3-3') in a plan
    if let Some(r) = drag_section_text(doc, view, drawing, xf, response, state, selection, mm) {
        return Some(r);
    }
    if response.drag_started_by(egui::PointerButton::Primary) {
        let p = response
            .ctx
            .input(|i| i.pointer.press_origin())
            .or(response.interact_pointer_pos())?;
        let w = xf.to_world(p);
        let hit = drawing.items.iter().rev().find_map(|it| match it {
            PlanItem::Tag { id, at, .. }
                if at.distance(w) < 3.0 * mm.max(6.0 / xf.scale as f64 / 3.0) =>
            {
                Some(*id)
            }
            PlanItem::Dimension {
                id, a, b, offset, ..
            } => {
                let n = (*b - *a).normalize_or_zero().perp() * *offset;
                (segment_distance(w, *a + n, *b + n) < 6.0 / xf.scale as f64).then_some(*id)
            }
            // a column's position mark in a structural plan (S1, HH, SH)
            PlanItem::Text { id, at, .. }
                if column_mark(doc.model(), *id) && at.distance(w) < 4.0 * mm =>
            {
                Some(*id)
            }
            // a room's tag, drawn as its lines of text
            // and the sizes written beside a stack's mark
            PlanItem::Annotation { id, item }
                if match doc.model().get(*id).map(|e| &e.kind) {
                    Some(ElementKind::Tag(_)) => true,
                    // a pipe's size label, or a stack's sizes
                    Some(ElementKind::Pipe(_)) => true,
                    // a fixture's or device's mark in a trade's plan
                    Some(ElementKind::Object(_)) => true,
                    // a tiling's mark "(600)(900)" (George 2026-11-24)
                    Some(ElementKind::Room(_)) => true,
                    _ => false,
                } =>
            {
                let pts = item.extent();
                let first = *pts.first()?;
                let (lo, hi) = pts
                    .iter()
                    .fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
                let pad = DVec2::splat(mm);
                (w.cmpge(lo - pad).all() && w.cmple(hi + pad).all()).then_some(*id)
            }
            _ => None,
        });
        // an underfloor heating table with no tag of its own yet (a
        // loop's added later): given one now, so it moves as the others
        // (George 2026-11-30)
        let hit = match hit.and_then(|id| doc.model().get(id)).map(|e| &e.kind) {
            Some(ElementKind::Room(r)) if r.ufh.is_some() => {
                let level = r.level;
                match creabim_geom::heatplan::untagged_table_at(doc.model(), level, view, mm, w) {
                    Some((room, part)) => {
                        let mut tag = Tag::new(view, room, DVec2::new(0.0, -9.0 * mm));
                        tag.ufh = true;
                        tag.ufh_loop = part.filter(|k| *k > 0).map(|k| k as u32);
                        let e = Element::new("Underfloor heating table", ElementKind::Tag(tag));
                        let id = e.id;
                        match doc.commit(Transaction::new("Move tag").insert(e)) {
                            Ok(_) => Some(id),
                            Err(_) => hit,
                        }
                    }
                    None => hit,
                }
            }
            _ => hit,
        };
        // a dimension's text under the pointer: that text is dragged, as
        // PilonDesigner's (ťahanie čísla kóty)
        let mut nth: std::collections::HashMap<ElementId, usize> = Default::default();
        let on_text = drawing.items.iter().find_map(|it| {
            let PlanItem::Dimension {
                id,
                a,
                b,
                offset,
                text,
                look,
                witness,
                place,
                ..
            } = it
            else {
                return None;
            };
            let k = nth.entry(*id).or_default();
            let i = *k;
            *k += 1;
            let linear = matches!(
                &doc.model().get(*id)?.kind,
                ElementKind::Dimension(d)
                    if d.view == view && d.kind == creabim_core::DimensionKind::Linear
            );
            if !linear {
                return None;
            }
            let g = dimension_geometry(*a, *b, *offset, *witness, look, mm).placed(place, mm);
            let q = g.patch(g.text_at, text, look, mm);
            let inside = (0..4).all(|j| (q[(j + 1) % 4] - q[j]).perp_dot(w - q[j]) >= 0.0);
            inside.then_some((*id, i, place.shift))
        });
        let mut which = None;
        state.anno_drag = match on_text {
            Some((id, i, shift)) => Some((id, w, shift, Some(i))),
            None => hit.and_then(|id| {
                let start = match &doc.model().get(id)?.kind {
                    // a tiling's mark: the one nearest, from where it sits
                    // on its line
                    ElementKind::Room(r) => {
                        let s = creabim_core::room::shape_of(doc.model(), r)?;
                        let (i, at) = r
                            .tilings()
                            .enumerate()
                            .filter(|(_, t)| !t.no_mark)
                            .filter_map(|(i, t)| {
                                creabim_core::room::tiling_mark_at(doc.model(), &s, t)
                                    .map(|(at, _)| (i, at))
                            })
                            .min_by(|x, y| x.1.distance(w).total_cmp(&y.1.distance(w)))?;
                        which = Some(i);
                        at
                    }
                    // a door's or window's mark from where it is drawn,
                    // its leader kept clear of the leaf
                    ElementKind::Tag(t) if t.view == view => drawing
                        .items
                        .iter()
                        .rev()
                        .find_map(|it| match it {
                            PlanItem::Tag {
                                id: i, anchor, at, ..
                            } if *i == id && !t.material => Some(*at - *anchor),
                            _ => None,
                        })
                        .filter(|_| {
                            matches!(doc.model().get(view).map(|e| &e.kind),
                                Some(ElementKind::View(v))
                                    if creabim_geom::annotate::tag_normal(doc.model(), v, t)
                                        .is_some())
                        })
                        .unwrap_or(t.offset),
                    ElementKind::Dimension(d) if d.view == view => DVec2::new(d.offset, 0.0),
                    // a sheet-metal item's mark (K-2): the bubble moves,
                    // its leader stays on the item (George 2026-11-22)
                    ElementKind::Flashing(_) => drawing.items.iter().find_map(|it| match it {
                        PlanItem::Tag {
                            id: i, anchor, at, ..
                        } if *i == id => Some(*at - *anchor),
                        _ => None,
                    })?,
                    // a fixture's mark moves, the fixture stays
                    ElementKind::Object(o) => o.mark.unwrap_or(DVec2::ZERO),
                    // a column's mark moves, its leader stays on it
                    ElementKind::Column(c) => c.mark_at.unwrap_or(DVec2::ZERO),
                    // a lintel's position mark moves, the lintel stays
                    // (George 2026-11-24)
                    // an RC beam's (prievlak's) its own
                    ElementKind::Beam(b) => match &b.lintel {
                        Some(l) => l.mark_at.unwrap_or(DVec2::ZERO),
                        None if creabim_core::structural::is_rc_beam(
                            doc.model(),
                            doc.model().get(id)?,
                        ) =>
                        {
                            b.mark_at.unwrap_or(DVec2::ZERO)
                        }
                        None => return None,
                    },
                    // a stack's mark: the circle moves, its riser stays;
                    // a run's size label moves, the pipe stays
                    ElementKind::Pipe(p) => drawing
                        .items
                        .iter()
                        .find_map(|it| match it {
                            PlanItem::Tag {
                                id: i, anchor, at, ..
                            } if *i == id => Some(*at - *anchor),
                            _ => None,
                        })
                        .unwrap_or(p.mark_in(Some(view)).unwrap_or(DVec2::ZERO)),
                    // a VZT device's position mark: the circle moves, its
                    // leader stays on the device (George 2026-11-25)
                    ElementKind::Valve(v) => drawing
                        .items
                        .iter()
                        .find_map(|it| match it {
                            PlanItem::Tag {
                                id: i, anchor, at, ..
                            } if *i == id => Some(*at - *anchor),
                            _ => None,
                        })
                        .unwrap_or(v.mark.unwrap_or(DVec2::ZERO)),
                    _ => return None,
                };
                Some((id, w, start, which))
            }),
        };
        state.anno_group.clear();
        if let Some((id, _, _, stretch)) = state.anno_drag {
            // several dimensions selected: their lines move together
            let line = stretch.is_none()
                && matches!(
                    doc.model().get(id).map(|e| &e.kind),
                    Some(ElementKind::Dimension(_))
                );
            if line && selection.contains(id) && selection.all().len() > 1 {
                for other in selection.all() {
                    if other == id {
                        continue;
                    }
                    let Some(ElementKind::Dimension(d)) = doc.model().get(other).map(|e| &e.kind)
                    else {
                        continue;
                    };
                    if d.view != view || d.kind != creabim_core::DimensionKind::Linear {
                        continue;
                    }
                    let n = drawing.items.iter().find_map(|it| match it {
                        PlanItem::Dimension { id: i, a, b, .. } if *i == other => {
                            Some((*b - *a).normalize_or_zero().perp())
                        }
                        _ => None,
                    });
                    if let Some(n) = n {
                        state.anno_group.push((other, d.offset, n));
                    }
                }
            } else {
                selection.only(id);
            }
            state.drag_owner = Some(response.id);
        }
    }
    if state.anno_drag.is_some() && state.drag_owner != Some(response.id) {
        return None;
    }
    let (id, grab, start, stretch) = state.anno_drag?;
    if response.drag_stopped() || !response.dragged() {
        state.anno_drag = None;
        return Some(None);
    }
    let p = xf.to_world(response.interact_pointer_pos()?);
    let square = match (
        doc.model().get(id).map(|e| &e.kind),
        doc.model().get(view).map(|e| &e.kind),
    ) {
        (Some(ElementKind::Tag(t)), Some(ElementKind::View(v))) if !t.material => {
            creabim_geom::annotate::tag_normal(doc.model(), v, t)
        }
        _ => None,
    };
    let r = match doc.model().get(id).map(|e| e.kind.clone()) {
        Some(ElementKind::Tag(_)) => doc.edit_merged(id, "Move tag", |e| {
            if let ElementKind::Tag(t) = &mut e.kind {
                t.offset = start + p - grab;
                // a door's or window's mark moves square to its wall only
                // and its leader is as long as it is dragged
                if let Some(n) = square {
                    t.offset = n * t.offset.dot(n);
                    t.elbow = None;
                    t.end = None;
                    t.placed = true;
                }
            }
        }),
        Some(ElementKind::Flashing(_)) => doc.edit_merged(id, "Move mark", |e| {
            if let ElementKind::Flashing(x) = &mut e.kind {
                x.mark_at = Some(start + p - grab);
            }
        }),
        Some(ElementKind::Object(_)) => doc.edit_merged(id, "Move mark", |e| {
            if let ElementKind::Object(x) = &mut e.kind {
                x.mark = Some(start + p - grab);
            }
        }),
        Some(ElementKind::Column(_)) => doc.edit_merged(id, "Move mark", |e| {
            if let ElementKind::Column(x) = &mut e.kind {
                x.mark_at = Some(start + p - grab);
            }
        }),
        Some(ElementKind::Beam(_)) => doc.edit_merged(id, "Move mark", |e| {
            if let ElementKind::Beam(x) = &mut e.kind {
                match &mut x.lintel {
                    Some(l) => l.mark_at = Some(start + p - grab),
                    None => x.mark_at = Some(start + p - grab),
                }
            }
        }),
        // a riser's mark is placed in each drawing on its own
        Some(ElementKind::Pipe(_)) => doc.edit_merged(id, "Move mark", |e| {
            if let ElementKind::Pipe(x) = &mut e.kind {
                x.set_mark_in(view, start + p - grab);
            }
        }),
        Some(ElementKind::Valve(_)) => doc.edit_merged(id, "Move mark", |e| {
            if let ElementKind::Valve(x) = &mut e.kind {
                x.mark = Some(start + p - grab);
            }
        }),
        // a tiling's mark slides along the tiling's line
        Some(ElementKind::Room(_)) => doc.edit_merged(id, "Move mark", |e| {
            if let ElementKind::Room(r) = &mut e.kind {
                if let Some(t) = r.tiling_mut(stretch.unwrap_or(0)) {
                    t.mark = Some(start + p - grab);
                }
            }
        }),
        Some(ElementKind::Dimension(_)) if stretch.is_some() => {
            let i = stretch.unwrap_or(0);
            let shift = start + p - grab;
            // let go near where it falls by itself: back there
            let home = shift.length() < 6.0 / xf.scale as f64;
            doc.edit_merged(id, "Move dimension text", |e| {
                if let ElementKind::Dimension(d) = &mut e.kind {
                    if d.texts.len() <= i {
                        d.texts.resize(i + 1, None);
                    }
                    d.texts[i] = (!home).then_some(shift);
                    if d.texts.iter().all(|t| t.is_none()) {
                        d.texts.clear();
                    }
                }
            })
        }
        Some(ElementKind::Dimension(_)) => {
            // move the line square to what it measures
            let item = drawing.items.iter().find_map(|it| match it {
                PlanItem::Dimension { id: i, a, b, .. } if *i == id => Some((*a, *b)),
                _ => None,
            });
            let Some((a, b)) = item else {
                return Some(None);
            };
            let n = (b - a).normalize_or_zero().perp();
            let offset = start.x + (p - grab).dot(n);
            // with the others selected, in one step
            let mut tx = Transaction::new("Move dimension line");
            let mut changed = 0;
            let moves = std::iter::once((id, offset)).chain(
                state
                    .anno_group
                    .iter()
                    .map(|(o, at, on)| (*o, at + (p - grab).dot(*on))),
            );
            for (i, to) in moves {
                let Some(before) = doc.model().get(i).cloned() else {
                    continue;
                };
                let mut after = before.clone();
                if let ElementKind::Dimension(d) = &mut after.kind {
                    d.offset = to;
                }
                if after != before {
                    tx = tx.replace(before, after);
                    changed += 1;
                }
            }
            if changed == 0 {
                return Some(None);
            }
            doc.commit_merged(tx)
        }
        _ => Ok(()),
    };
    Some(r.err().map(|e| e.to_string()))
}

/// Picks and drags the number of a surface finish in an elevation: where
/// it was put is kept in the elevation, by the finish (George 2026-12-24).
/// While dragged only its circle follows the pointer.
#[allow(clippy::too_many_arguments)]
fn drag_finish_mark(
    doc: &mut Document,
    view: ElementId,
    drawing: &Drawing,
    xf: &Xf,
    response: &egui::Response,
    state: &mut PlanState,
    selection: &mut Selection,
    mm: f64,
) -> Option<Option<String>> {
    use creabim_geom::finishlegend as fl;
    let primary = egui::PointerButton::Primary;
    let began = response.drag_started_by(primary);
    if began || response.clicked_by(primary) {
        state.finish_drag = None;
        state.finish_pick = None;
        let elevation = matches!(doc.model().get(view).map(|e| &e.kind),
            Some(ElementKind::View(v)) if fl::is_elevation(v));
        if elevation {
            let p = response
                .ctx
                .input(|i| i.pointer.press_origin())
                .or(response.interact_pointer_pos())?;
            let w = xf.to_world(p);
            if let Some(key) = fl::mark_at(doc.model(), view, &drawing.items, w, mm) {
                state.finish_pick = Some((view, key));
                if began {
                    state.finish_drag = Some(w);
                    state.drag_owner = Some(response.id);
                    selection.only(view);
                }
            }
        }
    }
    let grab = state.finish_drag?;
    if state.drag_owner != Some(response.id) {
        return None;
    }
    let to = response.interact_pointer_pos().map(|p| xf.to_world(p));
    if response.dragged() && !response.drag_stopped() {
        if let Some(to) = to {
            response.ctx.layer_painter(response.layer_id).circle_stroke(
                xf.to_screen(to),
                (2.2 * mm * xf.scale as f64) as f32,
                Stroke::new(1.5, accent_selected()),
            );
        }
        return Some(None);
    }
    state.finish_drag = None;
    let (Some(to), Some((_, key))) = (to, state.finish_pick.clone()) else {
        return Some(None);
    };
    let n = fl::mark_number(&key);
    let r = doc.edit_merged(view, "Move label", |e| {
        if let ElementKind::View(v) = &mut e.kind {
            let step = (to - grab) / mm;
            match v.label_moves.iter_mut().find(|m| m.of == view && m.n == n) {
                Some(m) => m.by += step,
                None => v.label_moves.push(creabim_core::LabelMove {
                    of: view,
                    n,
                    by: step,
                }),
            }
        }
    });
    Some(r.err().map(|e| e.to_string()))
}

/// Drags a drain fitting's label ("R125/160", "O160/125", "45°") in a
/// services plan: where it was dragged is kept in the view, by its pipe
/// and its number among the pipe's labels; the pipes stay (George
/// 2026-12-09).
#[allow(clippy::too_many_arguments)]
fn drag_fitting_label(
    doc: &mut Document,
    view: ElementId,
    drawing: &Drawing,
    xf: &Xf,
    response: &egui::Response,
    state: &mut PlanState,
    selection: &mut Selection,
    mm: f64,
) -> Option<Option<String>> {
    let moved = |doc: &Document, id: ElementId, n: u32| match doc.model().get(view).map(|e| &e.kind)
    {
        Some(ElementKind::View(v)) => v
            .label_moves
            .iter()
            .find(|m| m.of == id && m.n == n)
            .map_or(DVec2::ZERO, |m| m.by),
        _ => DVec2::ZERO,
    };
    if response.drag_started_by(egui::PointerButton::Primary) {
        let p = response
            .ctx
            .input(|i| i.pointer.press_origin())
            .or(response.interact_pointer_pos())?;
        let w = xf.to_world(p);
        let hit = drawing.items.iter().rev().find_map(|it| match it {
            PlanItem::Annotation { id, item }
                if matches!(
                    doc.model().get(*id).map(|e| &e.kind),
                    Some(ElementKind::Pipe(_) | ElementKind::Valve(_))
                ) =>
            {
                let creabim_geom::annotation::Shape::Note { at, .. } = item.shape else {
                    return None;
                };
                let pts = item.extent();
                let first = *pts.first()?;
                let (lo, hi) = pts
                    .iter()
                    .fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
                let pad = DVec2::splat(mm * 0.5);
                (w.cmpge(lo - pad).all() && w.cmple(hi + pad).all()).then_some((*id, at))
            }
            _ => None,
        });
        // a downpipe's mark "D3-110" in a ZTI plan (George 2026-12-13)
        if hit.is_none() {
            if let Some(id) = creabim_geom::rainplan::label_hit(doc.model(), &drawing.items, w, mm)
            {
                state.anno_drag = Some((id, w, moved(doc, id, 0), Some(0)));
                state.fitting_drag = true;
                state.drag_owner = Some(response.id);
                selection.only(id);
            }
        }
        if let Some((id, at)) = hit {
            // which of the pipe's labels: the one whose own place, moved
            // as the view keeps it, is where this one is
            // a drain accessory's: its only one
            let homes = match doc.model().get(id).map(|e| &e.kind) {
                Some(ElementKind::Valve(_)) => vec![(0, at)],
                _ => {
                    let nodes = creabim_services::fittings::drain_nodes(doc.model());
                    creabim_geom::mep::drain_label_homes(&nodes, id, mm)
                }
            };
            let n = homes
                .iter()
                .min_by(|a, b| {
                    let off =
                        |(k, home): &(u32, DVec2)| (*home + moved(doc, id, *k) * mm).distance(at);
                    off(a).total_cmp(&off(b))
                })
                .map(|(k, _)| *k);
            if let Some(n) = n {
                state.anno_drag = Some((id, w, moved(doc, id, n), Some(n as usize)));
                state.fitting_drag = true;
                state.drag_owner = Some(response.id);
                selection.only(id);
            }
        }
    }
    if !state.fitting_drag || state.drag_owner != Some(response.id) {
        return None;
    }
    let (id, grab, start, n) = state.anno_drag?;
    if response.drag_stopped() || !response.dragged() {
        state.anno_drag = None;
        state.fitting_drag = false;
        return Some(None);
    }
    let p = xf.to_world(response.interact_pointer_pos()?);
    let n = n? as u32;
    let by = start + (p - grab) / mm;
    let r = doc.edit_merged(view, "Move label", |e| {
        if let ElementKind::View(v) = &mut e.kind {
            match v.label_moves.iter_mut().find(|m| m.of == id && m.n == n) {
                Some(m) => m.by = by,
                None => v
                    .label_moves
                    .push(creabim_core::LabelMove { of: id, n, by }),
            }
        }
    });
    Some(r.err().map(|e| e.to_string()))
}

/// Starts dragging a roof truss's reactions written in a plan (George
/// 2026-12-12): kept in the view by the truss and its number among the
/// truss's reactions, paper mm, as a drain fitting's label is; the drag
/// then goes on in [`drag_fitting_label`].
#[allow(clippy::too_many_arguments)]
fn drag_reaction_label(
    doc: &Document,
    view: ElementId,
    drawing: &Drawing,
    xf: &Xf,
    response: &egui::Response,
    state: &mut PlanState,
    selection: &mut Selection,
    mm: f64,
) {
    if state.fitting_drag || !response.drag_started_by(egui::PointerButton::Primary) {
        return;
    }
    let Some(ElementKind::View(v)) = doc.model().get(view).map(|e| &e.kind) else {
        return;
    };
    if !v.truss_reactions {
        return;
    }
    let Some(p) = response
        .ctx
        .input(|i| i.pointer.press_origin())
        .or(response.interact_pointer_pos())
    else {
        return;
    };
    let w = xf.to_world(p);
    let hit = creabim_geom::statics::reaction_labels(doc.model(), &drawing.items)
        .into_iter()
        .rev()
        .find(|(_, _, q)| creabim_geom::statics::in_patches(q, w, mm * 0.5));
    if let Some((id, n, _)) = hit {
        let by = v
            .label_moves
            .iter()
            .find(|m| m.of == id && m.n == n)
            .map_or(DVec2::ZERO, |m| m.by);
        state.anno_drag = Some((id, w, by, Some(n as usize)));
        state.fitting_drag = true;
        state.drag_owner = Some(response.id);
        selection.only(id);
    }
}

/// Drags a label of a drawn schedule (a pipe's size, a fixture's or a
/// stack's mark in the water axonometry or the drain sections): it is
/// kept in the view, what it labels stays (George 2026-11-26).
fn drag_drawn_label(
    doc: &mut Document,
    view: ElementId,
    drawing: &Drawing,
    xf: &Xf,
    response: &egui::Response,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Option<Option<String>> {
    let moved = |doc: &Document, id: ElementId, n: u32| match doc.model().get(view).map(|e| &e.kind)
    {
        Some(ElementKind::View(v)) => v
            .label_moves
            .iter()
            .find(|m| m.of == id && m.n == n)
            .map_or(DVec2::ZERO, |m| m.by),
        _ => DVec2::ZERO,
    };
    if response.drag_started_by(egui::PointerButton::Primary) {
        let p = response
            .ctx
            .input(|i| i.pointer.press_origin())
            .or(response.interact_pointer_pos())?;
        let w = xf.to_world(p);
        let pad = DVec2::splat(0.8);
        let hit = creabim_geom::labels::found(view, &drawing.items)
            .into_iter()
            .rev()
            .find(|(_, _, lo, hi)| w.cmpge(*lo - pad).all() && w.cmple(*hi + pad).all());
        if let Some((id, n, _, _)) = hit {
            state.anno_drag = Some((id, w, moved(doc, id, n), Some(n as usize)));
            state.drag_owner = Some(response.id);
            selection.only(id);
        }
    }
    if state.anno_drag.is_some() && state.drag_owner != Some(response.id) {
        return None;
    }
    let (id, grab, start, n) = state.anno_drag?;
    if response.drag_stopped() || !response.dragged() {
        state.anno_drag = None;
        return Some(None);
    }
    let p = xf.to_world(response.interact_pointer_pos()?);
    let n = n? as u32;
    let by = start + p - grab;
    let r = doc.edit_merged(view, "Move label", |e| {
        if let ElementKind::View(v) = &mut e.kind {
            match v.label_moves.iter_mut().find(|m| m.of == id && m.n == n) {
                Some(m) => m.by = by,
                None => v
                    .label_moves
                    .push(creabim_core::LabelMove { of: id, n, by }),
            }
        }
    });
    Some(r.err().map(|e| e.to_string()))
}

/// Drags the text of a section's or an elevation's mark in a plan (the
/// "3-3'" at the line's end): kept in the plan view as the section's
/// label 0 (the line's start) or 1 (its end), paper mm; the section and
/// its arrows stay (George 2026-12-09).
#[allow(clippy::too_many_arguments)]
fn drag_section_text(
    doc: &mut Document,
    view: ElementId,
    drawing: &Drawing,
    xf: &Xf,
    response: &egui::Response,
    state: &mut PlanState,
    selection: &mut Selection,
    mm: f64,
) -> Option<Option<String>> {
    let is_section = |doc: &Document, id: ElementId| {
        matches!(
            doc.model().get(id).map(|e| &e.kind),
            Some(ElementKind::View(v)) if v.callout.is_none()
                && matches!(v.kind, creabim_core::ViewKind::Section { .. })
        )
    };
    let moved = |doc: &Document, id: ElementId, n: u32| match doc.model().get(view).map(|e| &e.kind)
    {
        Some(ElementKind::View(v)) => v
            .label_moves
            .iter()
            .find(|m| m.of == id && m.n == n)
            .map_or(DVec2::ZERO, |m| m.by),
        _ => DVec2::ZERO,
    };
    if response.drag_started_by(egui::PointerButton::Primary) {
        let p = response
            .ctx
            .input(|i| i.pointer.press_origin())
            .or(response.interact_pointer_pos())?;
        let w = xf.to_world(p);
        let pad = DVec2::splat(mm * 0.8);
        let hit = creabim_geom::markers::section_texts(doc.model(), &drawing.items)
            .into_iter()
            .rev()
            .find(|(_, _, lo, hi)| w.cmpge(*lo - pad).all() && w.cmple(*hi + pad).all());
        if let Some((id, n, _, _)) = hit {
            state.anno_drag = Some((id, w, moved(doc, id, n), Some(n as usize)));
            state.anno_group.clear();
            state.drag_owner = Some(response.id);
            selection.only(id);
        }
    }
    let (id, grab, start, n) = state.anno_drag?;
    if !is_section(doc, id) {
        return None;
    }
    if state.drag_owner != Some(response.id) {
        return Some(None);
    }
    if response.drag_stopped() || !response.dragged() {
        state.anno_drag = None;
        return Some(None);
    }
    let p = xf.to_world(response.interact_pointer_pos()?);
    let n = n? as u32;
    let by = start + (p - grab) / mm.max(1e-9);
    let r = doc.edit_merged(view, "Move section mark text", |e| {
        if let ElementKind::View(v) = &mut e.kind {
            match v.label_moves.iter_mut().find(|m| m.of == id && m.n == n) {
                Some(m) => m.by = by,
                None => v
                    .label_moves
                    .push(creabim_core::LabelMove { of: id, n, by }),
            }
        }
    });
    Some(r.err().map(|e| e.to_string()))
}

/// The far ends of the selected linear dimensions' witness lines in
/// `view`: the dimension, the line's normal, and each witness line.
pub(crate) fn selected_witness_ends(
    model: &creabim_core::Model,
    view: ElementId,
    selection: &Selection,
) -> Vec<(ElementId, DVec2, Vec<creabim_geom::annotate::WitnessEnd>)> {
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return vec![];
    };
    selection
        .all()
        .into_iter()
        .filter_map(|id| match model.get(id).map(|e| &e.kind) {
            Some(ElementKind::Dimension(d))
                if d.view == view && d.kind == creabim_core::DimensionKind::Linear =>
            {
                let (ends, n) = creabim_geom::annotate::witness_ends(model, v, d)?;
                Some((id, n, ends))
            }
            _ => None,
        })
        .collect()
}

/// Drag the far end of a selected dimension's witness line along it, as
/// PilonDesigner's: it snaps to the other witness lines' ends of the same
/// dimension (they line up) and back to its point. Returns `Some` while a
/// drag is in progress.
fn drag_witness(
    doc: &mut Document,
    view: ElementId,
    xf: &Xf,
    response: &egui::Response,
    state: &mut PlanState,
    selection: &Selection,
) -> Option<Option<String>> {
    let tol = 6.0 / xf.scale as f64;
    if response.drag_started_by(egui::PointerButton::Primary) {
        let p = response
            .ctx
            .input(|i| i.pointer.press_origin())
            .or(response.interact_pointer_pos())?;
        let w = xf.to_world(p);
        state.witness_drag = selected_witness_ends(doc.model(), view, selection)
            .into_iter()
            .flat_map(|(id, _, ends)| ends.into_iter().map(move |e| (id, e)))
            .filter(|(_, e)| e.start.distance(w) < tol)
            .min_by(|x, y| x.1.start.distance(w).total_cmp(&y.1.start.distance(w)))
            .map(|(id, e)| (id, e.index));
        if state.witness_drag.is_some() {
            state.drag_owner = Some(response.id);
        }
    }
    let (id, index) = state.witness_drag?;
    if state.drag_owner != Some(response.id) {
        return None;
    }
    if response.drag_stopped() || !response.dragged() {
        state.witness_drag = None;
        return Some(None);
    }
    let p = xf.to_world(response.interact_pointer_pos()?);
    let mut sel = Selection::default();
    sel.only(id);
    let (_, n, ends) = selected_witness_ends(doc.model(), view, &sel).pop()?;
    let me = *ends.iter().find(|e| e.index == index)?;
    let Some(ElementKind::Dimension(d)) = doc.model().get(id).map(|e| &e.kind) else {
        return Some(None);
    };
    let out = me.out(-n * d.offset.signum());
    let reach = (p - me.foot).dot(out).max(0.0);
    // its own point, else lined up with another witness line's end
    let natural = me.point.distance(me.foot);
    let mut to = Some(reach);
    if (reach - natural).abs() < tol {
        to = None;
    } else if let Some(r) = ends
        .iter()
        .filter(|e| e.index != index)
        .map(|e| e.reach())
        .filter(|r| (r - reach).abs() < tol)
        .min_by(|x, y| (x - reach).abs().total_cmp(&(y - reach).abs()))
    {
        to = Some(r);
    }
    let r = doc.edit_merged(id, "Move witness line end", |e| {
        if let ElementKind::Dimension(d) = &mut e.kind {
            if d.reach.len() <= index {
                d.reach.resize(index + 1, None);
            }
            d.reach[index] = to;
            if d.reach.iter().all(|r| r.is_none()) {
                d.reach.clear();
            }
        }
    });
    Some(r.err().map(|e| e.to_string()))
}

/// Snap to wall endpoints within 10 px, else to a 5 cm grid, as far as
/// `cfg` allows. With `ortho`, keep the segment from `from` horizontal or
/// vertical.
#[allow(clippy::too_many_arguments)]
fn snap(
    doc: &Document,
    level: ElementId,
    xf: &Xf,
    p: DVec2,
    from: Option<DVec2>,
    ortho: bool,
    exclude: &[ElementId],
    cfg: &snaps::SnapSettings,
) -> DVec2 {
    let mut p = p;
    if let (true, Some(a)) = (ortho, from) {
        let d = p - a;
        p = if d.x.abs() >= d.y.abs() {
            DVec2::new(p.x, a.y)
        } else {
            DVec2::new(a.x, p.y)
        };
    }
    let tol = 10.0 / xf.scale as f64;
    let mut best: Option<(f64, DVec2)> = None;
    for e in doc.model().iter() {
        if let ElementKind::Wall(w) = &e.kind {
            if w.level != level || exclude.contains(&e.id) || !cfg.allows(SnapKind::Endpoint) {
                continue;
            }
            for q in [w.start, w.end] {
                let d = q.distance(p);
                if d < tol && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, q));
                }
            }
        }
    }
    best.map(|(_, q)| q).unwrap_or_else(|| {
        if cfg.allows(SnapKind::Grid) {
            (p / 0.05).round() * 0.05
        } else {
            p
        }
    })
}

/// Fill a possibly concave polygon.
/// A slab's fill in its level's plan, under the pointer and selected.
const SLAB_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(60, 110, 200, 70);
const SLAB_SELECTED: Color32 = Color32::from_rgba_unmultiplied_const(240, 140, 50, 60);
/// The edge of the slab under the pointer.
const SLAB_EDGE: Color32 = Color32::from_rgb(60, 110, 200);

/// The slabs of `level` the plan's drawing shows in projection (not cut
/// through), with their outlines.
fn level_slabs(
    model: &creabim_core::Model,
    level: ElementId,
    plan: &Drawing,
) -> Vec<(ElementId, Vec<DVec2>)> {
    plan.items
        .iter()
        .filter_map(|it| match it {
            PlanItem::Polygon {
                id,
                pen: Pen::Projection,
                points,
            } if matches!(
                model.get(*id).map(|e| &e.kind),
                Some(ElementKind::Slab(s)) if s.level == level
            ) =>
            {
                Some((*id, points.clone()))
            }
            _ => None,
        })
        .collect()
}

/// The slab whose outline holds `p`; the smallest when they overlap.
fn slab_at(slabs: &[(ElementId, Vec<DVec2>)], p: DVec2) -> Option<ElementId> {
    slabs
        .iter()
        .filter(|(_, pts)| point_in_polygon(p, pts))
        .min_by(|a, b| signed_area(&a.1).abs().total_cmp(&signed_area(&b.1).abs()))
        .map(|(id, _)| *id)
}

/// The triangles filling an outline: by its own corners, or as bands
/// where it crosses itself.
enum Filled {
    Corners(Vec<[usize; 3]>),
    Bands(Vec<[DVec2; 3]>),
}

/// [`Filled`] of `points`, kept: the same fills are painted every frame.
fn filled(points: &[DVec2]) -> std::rc::Rc<Filled> {
    const KEPT: usize = 40_000;
    thread_local! {
        static FILLS: std::cell::RefCell<HashMap<u64, std::rc::Rc<Filled>>> =
            std::cell::RefCell::new(HashMap::new());
    }
    // mixed as SplitMix does: every fill's outline is read every frame
    let mut key = points.len() as u64;
    for v in points.iter().flat_map(|p| [p.x, p.y]) {
        key = (key ^ v.to_bits()).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        key ^= key >> 29;
    }
    FILLS.with_borrow_mut(|m| {
        if let Some(f) = m.get(&key) {
            return f.clone();
        }
        let tris = triangulate(points);
        let f = std::rc::Rc::new(if creabim_core::polygon::covers(points, &tris) {
            Filled::Corners(tris)
        } else {
            Filled::Bands(creabim_core::polygon::banded(points))
        });
        if m.len() >= KEPT {
            m.clear();
        }
        m.insert(key, f.clone());
        f
    })
}

pub fn fill_polygon(painter: &egui::Painter, xf: &Xf, points: &[DVec2], fill: Color32) {
    // nothing of it in the pane: most of a drawing zoomed into
    let on_screen =
        egui::Rect::from_points(&points.iter().map(|p| xf.to_screen(*p)).collect::<Vec<_>>());
    if !painter.clip_rect().intersects(on_screen) {
        return;
    }
    // filled whole even where its outline crosses itself (an elevation's
    // roof round a hood, George 2026-12-05)
    let mut mesh = egui::Mesh::default();
    match &*filled(points) {
        Filled::Corners(tris) => {
            mesh.reserve_vertices(points.len());
            mesh.reserve_triangles(tris.len());
            for p in points {
                mesh.colored_vertex(xf.to_screen(*p), fill);
            }
            for [a, b, c] in tris {
                mesh.add_triangle(*a as u32, *b as u32, *c as u32);
            }
        }
        Filled::Bands(bands) => {
            for t in bands {
                let at = mesh.vertices.len() as u32;
                for p in t {
                    mesh.colored_vertex(xf.to_screen(*p), fill);
                }
                mesh.add_triangle(at, at + 1, at + 2);
            }
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// The pivot cursor: a red and white ring with a cross, as in Blender.
pub fn draw_cursor(painter: &egui::Painter, at: Pos2) {
    let red = Color32::from_rgb(220, 50, 50);
    painter.circle_stroke(at, 7.0, Stroke::new(2.0, Color32::WHITE));
    painter.add(egui::Shape::dashed_line(
        &[
            at + Vec2::new(7.0, 0.0),
            at + Vec2::new(0.0, 7.0),
            at + Vec2::new(-7.0, 0.0),
            at + Vec2::new(0.0, -7.0),
            at + Vec2::new(7.0, 0.0),
        ],
        Stroke::new(2.0, red),
        4.0,
        4.0,
    ));
    for d in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
        painter.line_segment(
            [at + d * 9.0, at + d * 14.0],
            Stroke::new(1.0, Color32::BLACK),
        );
    }
}

/// Can a box take this element? Views and levels are left to clicks, so a
/// box round the building doesn't pick up its section marks.
pub fn box_selectable(doc: &Document, id: ElementId) -> bool {
    doc.model().get(id).is_some_and(|e| {
        !matches!(
            e.kind,
            ElementKind::View(_)
                | ElementKind::Level(_)
                | ElementKind::Sheet(_)
                | ElementKind::Viewport(_)
        )
    })
}

pub fn hit_test(items: &[PlanItem], p: DVec2, tol: f64, mm: f64) -> Option<ElementId> {
    hit_all(items, p, tol, mm).first().copied()
}

/// Every element whose linework is at `p`, in the order a click takes
/// them: annotations, then symbols (doors and windows over the walls they
/// sit in), then fills (a tinted element over the wall it is inside),
/// then lines; each once.
pub fn hit_all(items: &[PlanItem], p: DVec2, tol: f64, mm: f64) -> Vec<ElementId> {
    let mut out: Vec<ElementId> = Vec::new();
    let mut found = |id: ElementId| {
        if !out.contains(&id) {
            out.push(id);
        }
    };
    // symbols (doors, windows) win over the walls they sit in
    let near_line = |a: DVec2, b: DVec2| segment_distance(p, a, b) < tol;
    // annotations sit on top of everything
    for it in items.iter().rev() {
        match it {
            PlanItem::Tag { id, at, .. } if p.distance(*at) < (3.0 * mm).max(tol) => found(*id),
            // anywhere in the box of one with several lines
            PlanItem::Tag {
                id,
                at,
                text,
                round: false,
                look,
                ..
            } if text.contains('\n') => {
                let g = annotate::tag_geometry(*at, *at, None, text, false, look, mm);
                let half = g
                    .outline
                    .iter()
                    .chain(g.texts.iter().map(|t| &t.0))
                    .fold(DVec2::ZERO, |h, q| h.max((*q - *at).abs()));
                if (p - *at).abs().cmple(half).all() {
                    found(*id);
                }
            }
            PlanItem::Annotation { id, item } if item.hit(p, tol, mm) => found(*id),
            PlanItem::Dimension {
                id, a, b, offset, ..
            } => {
                let n = (*b - *a).normalize_or_zero().perp() * *offset;
                let text = (*a + *b) / 2.0 + n;
                if near_line(*a + n, *b + n) || p.distance(text) < (3.0 * mm).max(tol) {
                    found(*id);
                }
            }
            PlanItem::Text {
                id,
                at,
                text,
                size,
                align,
                ..
            } if *id != ElementId::NIL => {
                // schedule rows: anywhere along the row's height
                let w = paper::text_width(text, *size) * mm;
                let x0 = match align {
                    paper::Anchor::Start => at.x,
                    paper::Anchor::Middle => at.x - w / 2.0,
                    paper::Anchor::End => at.x - w,
                };
                if (p.y - at.y).abs() < size * mm && p.x >= x0 - tol && p.x <= x0 + w + tol {
                    found(*id);
                }
            }
            _ => {}
        }
    }
    for it in items.iter().rev() {
        match it {
            // a working outline (kind of surface) is often drawn along a
            // paved area's edge: its line wins over the fill it runs on
            PlanItem::Line {
                id,
                pen: Pen::Symbol | Pen::Working,
                a,
                b,
            } if near_line(*a, *b) => found(*id),
            PlanItem::Arc {
                id,
                center,
                radius,
                pen,
                start,
                end,
            } if !matches!(pen, Pen::Underlay | Pen::Hidden)
                && (p.distance(*center) - radius).abs() < tol
                && on_arc_span(p, *center, *radius, *start, *end, tol) =>
            {
                found(*id)
            }
            // view marks and grid ends: their arrow or their bubble
            PlanItem::Polygon {
                id,
                pen: Pen::Symbol,
                points,
            } if point_in_polygon(p, points) => found(*id),
            PlanItem::Label { id, at, text }
                if text.chars().count() <= 3 && p.distance(*at) < tol * 1.2 =>
            {
                found(*id)
            }
            _ => {}
        }
    }
    // a niche below or above the cut is drawn dashed in the wall's fill:
    // a click inside its outline takes it, not the wall round it
    for it in items.iter().rev() {
        if let PlanItem::Room { id, points, .. } = it {
            if point_in_polygon(p, points)
                && items.iter().any(|x| {
                    matches!(x, PlanItem::Line { id: i, pen: Pen::Hidden | Pen::Overhead, .. } if i == id)
                })
            {
                found(*id);
            }
        }
    }
    for it in items.iter().rev() {
        match it {
            PlanItem::Fill { id, points, .. }
            | PlanItem::Tint { id, points, .. }
            | PlanItem::Shade { id, points, .. }
                // (an elevation's shadows belong to nothing)
                if *id != ElementId::NIL && point_in_polygon(p, points) =>
            {
                found(*id)
            }
            _ => {}
        }
    }
    for it in items.iter().rev() {
        match it {
            PlanItem::Line { id, a, b, pen }
                if !matches!(pen, Pen::Underlay | Pen::Hidden) && near_line(*a, *b) =>
            {
                found(*id)
            }
            PlanItem::Polygon { id, points, pen } if *pen != Pen::Hidden => {
                let n = points.len();
                if (0..n).any(|i| near_line(points[i], points[(i + 1) % n])) {
                    found(*id);
                }
            }
            _ => {}
        }
    }
    // what is in the cut wins over what is drawn dashed below or above it:
    // a click in a door's opening takes the door, not the footing under it
    let mut boxes: Vec<(ElementId, DVec2, DVec2)> = vec![];
    for it in items {
        let (id, pts): (ElementId, Vec<DVec2>) = match it {
            PlanItem::Line {
                id,
                pen: Pen::Symbol,
                a,
                b,
            } => (*id, vec![*a, *b]),
            PlanItem::Arc {
                id,
                pen: Pen::Symbol,
                center,
                radius,
                start,
                end,
            } => (
                *id,
                (0..=8)
                    .map(|i| {
                        let t = start + (end - start) * i as f64 / 8.0;
                        *center + DVec2::from_angle(t) * *radius
                    })
                    .collect(),
            ),
            _ => continue,
        };
        let lo = pts.iter().fold(DVec2::splat(f64::MAX), |m, q| m.min(*q));
        let hi = pts.iter().fold(DVec2::splat(f64::MIN), |m, q| m.max(*q));
        match boxes.iter_mut().find(|b| b.0 == id) {
            Some(b) => {
                b.1 = b.1.min(lo);
                b.2 = b.2.max(hi);
            }
            None => boxes.push((id, lo, hi)),
        }
    }
    let below = |id: &ElementId| {
        items.iter().all(|it| match it {
            PlanItem::Line { id: i, pen, .. }
            | PlanItem::Arc { id: i, pen, .. }
            | PlanItem::Polygon { id: i, pen, .. } => i != id || *pen == Pen::Hidden,
            _ => true,
        })
    };
    let mut hidden: Vec<ElementId> = vec![];
    for it in items.iter().rev() {
        let hit = match it {
            PlanItem::Line {
                id,
                pen: Pen::Hidden,
                a,
                b,
            } if near_line(*a, *b) => Some(*id),
            PlanItem::Arc {
                id,
                pen: Pen::Hidden,
                center,
                radius,
                ..
            } if (p.distance(*center) - radius).abs() < tol => Some(*id),
            PlanItem::Polygon {
                id,
                pen: Pen::Hidden,
                points,
            } if {
                let n = points.len();
                (0..n).any(|i| near_line(points[i], points[(i + 1) % n]))
            } =>
            {
                Some(*id)
            }
            _ => None,
        };
        if let Some(id) = hit {
            if !hidden.contains(&id) {
                hidden.push(id);
            }
        }
    }
    if hidden.iter().any(below) {
        for (id, lo, hi) in &boxes {
            let (lo, hi) = (*lo - DVec2::splat(tol), *hi + DVec2::splat(tol));
            if p.cmpge(lo).all() && p.cmple(hi).all() {
                found(*id);
            }
        }
    }
    for id in hidden {
        found(id);
    }
    // rooms last: a click inside one that finds nothing else picks it; the
    // smallest first, so a niche's recess or a door's gap wins over the
    // room it opens into
    let mut inside: Vec<(f64, ElementId)> = items
        .iter()
        .rev()
        .filter_map(|it| match it {
            PlanItem::Room { id, points, .. } if point_in_polygon(p, points) => {
                Some((signed_area(points).abs(), *id))
            }
            _ => None,
        })
        .collect();
    inside.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, id) in inside {
        found(id);
    }
    out
}

fn segment_distance(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

pub(crate) fn point_in_polygon(p: DVec2, poly: &[DVec2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

fn place_opening(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    tool: Tool,
    state: &PlanState,
    selection: &mut Selection,
) -> Result<(), creabim_core::ModelError> {
    let mut best: Option<(f64, ElementId, f64, f64)> = None;
    // the wall the pointer showed wins (Tab may have moved past the first)
    let shown = state
        .host_pick
        .filter(|h| crate::memberstool::walls_at(doc.model(), level, p).contains(h));
    for e in doc.model().iter() {
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        if w.level != level || shown.is_some_and(|h| h != e.id) {
            continue;
        }
        // round the arc on a curved wall
        let (u, d) = w.along(p);
        if d <= w.thickness.max(0.3) && best.is_none_or(|b| d < b.0) {
            best = Some((d, e.id, u, w.length()));
        }
    }
    if tool == Tool::Opening {
        let host = state.members.hole_host;
        if host >= 2 || (host == 0 && best.is_none()) {
            return place_slab_penetration(doc, level, p, state, selection);
        }
    }
    let Some((_, host, u, len)) = best else {
        return Ok(());
    };
    // the sizes in the bar (a type, when picked, sets its own)
    let m = &state.members;
    let (kind, [mut width, mut height, sill], name) = match tool {
        Tool::Door if m.garage.is_some() => (OpeningKind::Door, m.garage_size, "Garage door"),
        Tool::Door => (OpeningKind::Door, m.door, "Door"),
        Tool::Opening => (OpeningKind::Hole, m.hole, "Penetration"),
        Tool::Niche => (OpeningKind::Niche, m.niche, "Niche"),
        _ => (OpeningKind::Window, m.window, "Window"),
    };
    // a door's sizes in the bar are its leaf's: the opening follows
    // from them and the frame
    let garage = m.garage.filter(|_| kind == OpeningKind::Door);
    let leaf = (kind == OpeningKind::Door && garage.is_none()).then_some(
        creabim_core::joinery::DoorSpec {
            frame: creabim_core::joinery::DoorFrame::Lining,
            leaf: creabim_core::joinery::DoorMaterial::Timber,
            nom_width: width,
            nom_height: height,
            fire: None,
            jamb: None,
            slide: (m.slide)
                .map(|k| creabim_core::sliding::SlidingDoor::fitting(k, doc.model(), host)),
        },
    );
    if let Some(d) = &leaf {
        (width, height) = d.opening();
    }
    let mut e = state.typed(
        doc.model(),
        Element::new(
            name,
            ElementKind::Opening(Opening {
                niche_depth: None,
                head: None,
                garage: None,
                host,
                kind,
                offset: 0.0,
                sill,
                width,
                height,
                material: None,
                frame: Default::default(),
                flip_hand: false,
                flip_facing: false,
                no_outer_sill: false,
                no_inner_sill: false,
                threshold: false,
                threshold_material: None,
                penetration: None,
                setback: None,
                reveal: None,
                division: None,
                door: None,
                texts: None,
                performance: if kind == OpeningKind::Window {
                    creabim_core::joinery::default_window_performance()
                } else {
                    None
                },
            }),
        ),
    );
    // centred on the click, as wide as its type makes it
    let typed = e.of_type.is_some();
    if let ElementKind::Opening(o) = &mut e.kind {
        if !typed {
            o.door = leaf;
            o.garage = garage.map(creabim_core::garage::GarageDoor::new);
        }
        // as the bar says, else as its type has it
        if let Some(k) =
            (state.members.head).filter(|_| kind != OpeningKind::Niche && !o.is_garage())
        {
            o.head = Some(creabim_core::headshape::Head::new(k));
        }
        if kind == OpeningKind::Hole && state.members.hole_round {
            o.penetration = Some(creabim_core::Penetration {
                round: true,
                ..Default::default()
            });
            o.height = o.width;
        }
        // the profession it is drawn in owns it: only its drawings and the
        // architect's show it (George 2026-12-12)
        if kind == OpeningKind::Hole {
            if let Some(t) = drawing_trade(doc.model(), state.in_view) {
                o.penetration.get_or_insert_with(Default::default).trade = Some(t);
            }
        }
        if kind == OpeningKind::Niche {
            o.niche_depth = Some(state.members.niche_depth);
            // into the interior face, or the exterior's
            o.flip_facing = state.members.niche_outside;
        }
        if o.width > len {
            return Ok(());
        }
        o.offset = (u - o.width / 2.0).clamp(0.0, len - o.width);
        // set from the storey's floor, whatever the wall's base
        let from_floor = o.sill;
        o.set_sill_from_floor(doc.model(), from_floor);
        // clear of a corner (MU23)
        creabim_core::walls::clamp_opening(doc.model(), o);
    }
    selection.only(e.id);
    let mut tx = Transaction::new(format!("Place {}", name.to_lowercase())).insert(e.clone());
    // tagged at once in the plans of its level (holes take none)
    if state.tag_new && !matches!(kind, OpeningKind::Hole | OpeningKind::Niche) {
        let mut m = doc.model().clone();
        if tx.apply(&mut m).is_ok() {
            for t in tags_on_placement(&m, &[e.id]) {
                tx = tx.insert(t);
            }
        }
    }
    doc.commit(tx)
}

/// The Penetration tool off a wall: a penetration through the floor slab
/// of `level` under `p`, else (or, set so, only) through the slab of the
/// storey over it, the ceiling (PilonDesigner's host Auto, Floor, Ceiling).
fn place_slab_penetration(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    state: &PlanState,
    selection: &mut Selection,
) -> Result<(), creabim_core::ModelError> {
    let m = doc.model();
    let host = state.members.hole_host;
    let here = m.level(level).map_or(0.0, |l| l.elevation);
    let above = m
        .levels()
        .map(|(e, l)| (e.id, l.elevation))
        .filter(|(_, z)| *z > here + 1e-6)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|x| x.0);
    let slab_at = |lv: ElementId| {
        m.iter().find_map(|e| match &e.kind {
            ElementKind::Slab(s)
                if s.level == lv && creabim_core::polygon::contains(&s.outline(), p) =>
            {
                Some(s.clone())
            }
            _ => None,
        })
    };
    let slab = match host {
        2 => slab_at(level),
        3 => above.and_then(slab_at),
        _ => slab_at(level).or_else(|| above.and_then(slab_at)),
    };
    let Some(slab) = slab else {
        return Ok(());
    };
    let mm = &state.members;
    let size = if mm.hole_round {
        [mm.hole[0], mm.hole[0]]
    } else {
        [mm.hole[0], mm.hole[1]]
    };
    let pen = creabim_core::Penetration {
        round: mm.hole_round,
        size: Some(size),
        trade: drawing_trade(m, state.in_view),
        ..Default::default()
    };
    let shaft = creabim_core::Shaft::through_slab(&slab, pen, p);
    let e = Element::new("Penetration", ElementKind::Shaft(shaft));
    selection.only(e.id);
    doc.commit(Transaction::new("Place penetration").insert(e))
}

/// The trade whose drawing the view `view` is, the one a penetration
/// drawn in it belongs to: none in the architect's, the structural
/// engineer's or the coordination drawings.
fn drawing_trade(
    model: &creabim_core::Model,
    view: Option<ElementId>,
) -> Option<creabim_core::viewmodes::Trade> {
    use creabim_core::viewmodes::DisplayMode;
    match view.and_then(|v| model.get(v)).map(|e| &e.kind) {
        Some(ElementKind::View(v))
            if DisplayMode::of(v) == DisplayMode::Services && !v.coordination =>
        {
            v.trade
        }
        _ => None,
    }
}

/// The pane behaviour for a view.
pub fn pane_kind(v: &View) -> PaneKind {
    match v.kind {
        ViewKind::Plan { level, .. } => PaneKind::Plan { level },
        ViewKind::Section { start, end, .. } => PaneKind::Section { start, end },
        ViewKind::Axonometric { .. } => PaneKind::Axonometric,
        ViewKind::Schedule { .. } => PaneKind::Schedule,
    }
}

/// The points of the shape being drawn in a view, in its drawing
/// coordinates: a slab outline, a sketch, a railing path or a chain of
/// walls. Alignment tracking lines the next point up with them.
fn shape_points(
    state: &PlanState,
    view: ElementId,
    kind: PaneKind,
    from_pane: &dyn Fn(DVec3) -> DVec2,
) -> Vec<DVec2> {
    let level = match kind {
        PaneKind::Plan { level } => Some(level),
        _ => None,
    };
    if let Some(o) = state.outline.as_ref().filter(|o| Some(o.level) == level) {
        return o.points.clone();
    }
    if let Some(d) = state.sketch.as_ref().filter(|d| d.pane == Some(view)) {
        return d
            .points
            .iter()
            .map(|p| from_pane(d.plane.to_model(*p)))
            .collect();
    }
    if level.is_some() && !state.members.path.is_empty() {
        return state.members.path.clone();
    }
    if level.is_some() && !state.members.flashing.trace.is_empty() {
        return state.members.flashing.trace.clone();
    }
    if crate::detailtool::drafts(state.tool) && state.details.view == Some(view) {
        return state.details.path.clone();
    }
    match (&state.chain, state.pending) {
        ((Some(l), pts), Some(_)) if Some(*l) == level => pts.clone(),
        _ => vec![],
    }
}

/// Rest on a point or edge for a moment (or press Q over it) and it becomes
/// a snap reference in this view, its guide lines showing; rest on one
/// again and it goes. Returns a status message when one is picked or
/// dropped.
/// An Align click is not a rest: the pointer left still on the edge it
/// clicked doesn't make guides there, so the message for the click stays.
fn click_is_not_a_rest(
    state: &mut PlanState,
    tool: Tool,
    clicked: bool,
    under: Option<snaps::Reference>,
    now: f64,
) {
    if let (Tool::Align, true, Some(r)) = (tool, clicked, under) {
        state.ref_rest = Some((r, now, true));
    }
}

/// Most edges kept for parallel helper lines at once; the oldest goes.
const PARALLEL_EDGES: usize = 3;

/// Keep edge `a`–`b` of `view` for a line drawn parallel to it: the last
/// few run over, newest last, one per direction and line.
fn take_parallel(state: &mut PlanState, view: ElementId, a: DVec2, b: DVec2) {
    if a.distance(b) < 1e-6 {
        return;
    }
    if state.par_edges.0 != Some(view) {
        state.par_edges = (Some(view), vec![]);
    }
    let list = &mut state.par_edges.1;
    let d = (b - a).normalize();
    // the same line (or one parallel to it) again: moved to the end
    list.retain(|(p, q)| (*q - *p).normalize().perp_dot(d).abs() > 1e-6);
    list.push((a, b));
    while list.len() > PARALLEL_EDGES {
        list.remove(0);
    }
}

fn rest_reference(
    state: &mut PlanState,
    view: ElementId,
    under: Option<snaps::Reference>,
    now: f64,
    key: bool,
) -> Option<String> {
    const DWELL: f64 = REST_DWELL;
    let Some(r) = under else {
        state.ref_rest = None;
        return None;
    };
    let toggle = match state.ref_rest {
        Some((q, since, done)) if q.same(&r) => {
            let due = !done && (key || now - since > DWELL);
            state.ref_rest = Some((q, since, done || due));
            due
        }
        _ => {
            state.ref_rest = Some((r, now, key));
            key
        }
    };
    if !toggle {
        return None;
    }
    let refs = state.refs.entry(view).or_default();
    let what = match r {
        snaps::Reference::Point { .. } => "point",
        snaps::Reference::Edge { arc: Some(_), .. } => "arc",
        snaps::Reference::Edge { .. } => "edge",
    };
    if let Some(i) = refs.iter().position(|q| q.same(&r)) {
        refs.remove(i);
        return Some(format!("Dropped the {what}'s guide lines."));
    }
    refs.push(r);
    while refs.len() > snaps::max_references() {
        refs.remove(0);
    }
    state.refs_used.insert(view, now);
    Some(format!(
        "Guide lines from this {what}: where they cross snaps. They go when not used for a few seconds; K keeps one."
    ))
}

/// How long the pointer rests on a point or edge before it becomes a
/// snap reference, as ArchiCAD's hover delay.
pub const REST_DWELL: f64 = 0.6;

/// Seconds a view's guide lines last with nothing using them.
pub const REF_FADE: f64 = 6.0;

/// Drop a view's references once nothing has used them for [`REF_FADE`].
fn fade_references(state: &mut PlanState, view: ElementId, now: f64, used: bool) {
    if state.refs.get(&view).is_none_or(|r| r.is_empty()) {
        state.refs_used.remove(&view);
        return;
    }
    let last = state.refs_used.entry(view).or_insert(now);
    if used {
        *last = now;
    } else if now - *last > REF_FADE {
        state.refs.remove(&view);
        state.refs_used.remove(&view);
    }
}

/// While drawing, a point snapped to and rested on for a moment joins the
/// points tracked (the last few of them), as in SketchUp.
fn rest_on(
    state: &mut PlanState,
    view: ElementId,
    snap: Option<snaps::Snap>,
    drawing: bool,
    now: f64,
) {
    const DWELL: f64 = 0.4;
    const KEEP: usize = 4;
    if !drawing {
        state.rested.1.clear();
        state.rest = None;
        return;
    }
    if state.rested.0 != Some(view) {
        state.rested = (Some(view), vec![]);
    }
    let Some(p) = snap.filter(|s| s.kind.is_point()).map(|s| s.p.truncate()) else {
        state.rest = None;
        return;
    };
    match state.rest {
        Some((q, since)) if q.distance(p) < 1e-9 => {
            let pts = &mut state.rested.1;
            if now - since > DWELL && !pts.iter().any(|r| r.distance(p) < 1e-9) {
                pts.push(p);
                if pts.len() > KEEP {
                    pts.remove(0);
                }
            }
        }
        _ => state.rest = Some((p, now)),
    }
}

/// What Measure shows for the distance from `a` to `b`: its length, its
/// run across and up, and its angle.
fn measure_text(a: DVec2, b: DVec2) -> String {
    let d = b - a;
    let deg = d.y.atan2(d.x).to_degrees().rem_euclid(360.0);
    format!(
        "{} (Δx {}, Δy {}, {}°)",
        crate::units::len(d.length()),
        crate::units::len(d.x.abs()),
        crate::units::len(d.y.abs()),
        crate::i18n::num(deg, 1)
    )
}

/// The distance Measure is taking or took from `a` to `b`: the line, its
/// runs across and up dashed, both ends marked and the values on pills.
fn draw_measure(
    painter: &egui::Painter,
    to_screen: &dyn Fn(DVec2) -> Pos2,
    a: DVec2,
    b: DVec2,
    pal: &crate::theme::Palette,
) {
    let ink = crate::theme::interaction();
    let (sa, sb) = (to_screen(a), to_screen(b));
    let corner = DVec2::new(b.x, a.y);
    let sc = to_screen(corner);
    let d = b - a;
    let both = d.x.abs() > 1e-3 && d.y.abs() > 1e-3;
    if both {
        let thin = Stroke::new(1.0, ink.gamma_multiply(0.6));
        painter.extend(egui::Shape::dashed_line(&[sa, sc, sb], thin, 6.0, 4.0));
    }
    painter.line_segment([sa, sb], Stroke::new(1.5, ink));
    for p in [sa, sb] {
        let s = Stroke::new(1.5, ink);
        painter.line_segment([p - Vec2::new(5.0, 5.0), p + Vec2::new(5.0, 5.0)], s);
        painter.line_segment([p - Vec2::new(5.0, -5.0), p + Vec2::new(5.0, -5.0)], s);
    }
    let look = crate::handles::PillLook::of(pal);
    let centred = |at: Pos2, text: &str| {
        let w = painter
            .layout_no_wrap(text.to_owned(), egui::FontId::proportional(11.5), look.text)
            .size();
        crate::handles::plain_pill(painter, at - (w + Vec2::new(14.0, 6.0)) / 2.0, text, &look);
    };
    centred(
        sa + (sb - sa) / 2.0,
        &format!(
            "{} {}",
            crate::i18n::tr("Length"),
            crate::units::len(d.length())
        ),
    );
    if both {
        centred(
            sa + (sc - sa) / 2.0,
            &format!("Δx {}", crate::units::len(d.x.abs())),
        );
        centred(
            sc + (sb - sc) / 2.0,
            &format!("Δy {}", crate::units::len(d.y.abs())),
        );
        let deg = d.y.atan2(d.x).to_degrees().rem_euclid(360.0);
        crate::handles::plain_pill(
            painter,
            sb + Vec2::new(14.0, 14.0),
            &format!("{} {}°", crate::i18n::tr("Angle"), crate::i18n::num(deg, 1)),
            &look,
        );
    }
}

#[cfg(test)]
mod dimension_chain_tests {
    use super::*;

    #[test]
    fn a_continuous_chain_stays_on_one_line_and_rows_snap_together() {
        // MU23 board: continuous dimensions, and lines onto other lines
        let mut doc = creabim_core::Document::from_model(creabim_core::starter::starter_house());
        let view = doc
            .model()
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::View(v) if matches!(v.kind, creabim_core::ViewKind::Plan { .. })))
            .unwrap()
            .id;
        let mut state = PlanState {
            dim_chain: true,
            dim_short: false,
            ..Default::default()
        };
        let mut sel = Selection::default();
        let h = |x: f64| (HostPoint::free(DVec2::new(x, 0.0)), DVec2::new(x, 0.0));
        let ax = creabim_core::DimAxis::Horizontal;
        let mut click =
            |doc: &mut creabim_core::Document, state: &mut PlanState, x: f64, raw: DVec2| {
                dimension_tool(doc, view, h(x), raw, ax, state, &mut sel, &[], 0.1).unwrap();
            };
        click(&mut doc, &mut state, 0.0, DVec2::ZERO);
        click(&mut doc, &mut state, 2.0, DVec2::ZERO);
        click(&mut doc, &mut state, 1.0, DVec2::new(1.0, 1.5)); // the line, 1.5 up
        click(&mut doc, &mut state, 5.0, DVec2::ZERO); // the chain goes on
        click(&mut doc, &mut state, 6.5, DVec2::ZERO);
        // one dimension line through all four points (PilonDesigner's chain)
        let chain = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Dimension(d) if d.view == view && d.is_chain() => Some(d.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(chain.len(), 1, "{chain:?}");
        let d = &chain[0];
        let mut xs: Vec<f64> = {
            let ElementKind::View(v) = &doc.model().get(view).unwrap().kind else {
                unreachable!()
            };
            // (points on a wall are kept on it: where they stand)
            d.points()
                .map(|p| {
                    let x = annotate::resolve(doc.model(), v, p).unwrap().x;
                    (x * 1e6).round() / 1e6
                })
                .collect()
        };
        xs.sort_by(f64::total_cmp);
        assert_eq!(xs, vec![0.0, 2.0, 5.0, 6.5]);
        assert!((d.offset - 1.5).abs() < 1e-9, "on one line: {d:?}");
        // a new row placed near another dimension's line lands on it
        state.cancel();
        state.dim_chain = false;
        let others = [(DVec2::new(0.0, 0.0), DVec2::new(2.0, 0.0), 3.0)];
        dimension_tool(
            &mut doc,
            view,
            h(10.0),
            DVec2::ZERO,
            ax,
            &mut state,
            &mut sel,
            &others,
            0.2,
        )
        .unwrap();
        dimension_tool(
            &mut doc,
            view,
            h(12.0),
            DVec2::ZERO,
            ax,
            &mut state,
            &mut sel,
            &others,
            0.2,
        )
        .unwrap();
        dimension_tool(
            &mut doc,
            view,
            h(11.0),
            DVec2::new(11.0, 3.1),
            ax,
            &mut state,
            &mut sel,
            &others,
            0.2,
        )
        .unwrap();
        let last = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Dimension(d) if d.view == view && !d.is_chain() => Some(d.offset),
                _ => None,
            })
            .last()
            .unwrap();
        assert!((last - 3.0).abs() < 1e-9, "{last}");
    }

    #[test]
    fn a_click_on_a_chain_point_takes_it_out_and_the_line_stays() {
        let mut doc = creabim_core::Document::from_model(creabim_core::starter::starter_house());
        let view = doc
            .model()
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::View(v) if matches!(v.kind, creabim_core::ViewKind::Plan { .. })))
            .unwrap()
            .id;
        let mut state = PlanState::default();
        let mut sel = Selection::default();
        let h = |x: f64| (HostPoint::free(DVec2::new(x, 0.0)), DVec2::new(x, 0.0));
        let ax = creabim_core::DimAxis::Horizontal;
        for (x, raw) in [
            (0.0, DVec2::ZERO),
            (2.0, DVec2::ZERO),
            (1.0, DVec2::new(1.0, 1.5)),
            (5.0, DVec2::ZERO),
        ] {
            dimension_tool(
                &mut doc,
                view,
                h(x),
                raw,
                ax,
                &mut state,
                &mut sel,
                &[],
                0.1,
            )
            .unwrap();
        }
        let id = state.chain_dim.unwrap();
        let chain = |doc: &creabim_core::Document| match &doc.model().get(id).unwrap().kind {
            ElementKind::Dimension(d) => (id, d.clone()),
            _ => unreachable!(),
        };
        // take out its first point: the next one in becomes its end
        state.continue_chain(id, h(5.0));
        dimension_tool(
            &mut doc,
            view,
            h(0.0),
            DVec2::ZERO,
            ax,
            &mut state,
            &mut sel,
            &[],
            0.1,
        )
        .unwrap();
        let (_, d) = chain(&doc);
        let mut xs: Vec<f64> = {
            let ElementKind::View(v) = &doc.model().get(view).unwrap().kind else {
                unreachable!()
            };
            // (points on a wall are kept on it: where they stand)
            d.points()
                .map(|p| {
                    let x = annotate::resolve(doc.model(), v, p).unwrap().x;
                    (x * 1e6).round() / 1e6
                })
                .collect()
        };
        xs.sort_by(f64::total_cmp);
        assert_eq!(xs, vec![2.0, 5.0]);
        assert!(!d.is_chain());
        let ElementKind::View(v) = &doc.model().get(view).unwrap().kind else {
            unreachable!()
        };
        let items = creabim_geom::annotate::linear_items(doc.model(), v, id, &d);
        let PlanItem::Dimension { a, offset, .. } = &items[0] else {
            panic!()
        };
        assert!(
            (a.y + offset - 1.5).abs() < 1e-9,
            "the line stays: {items:?}"
        );
        // a two-point one keeps its points
        dimension_tool(
            &mut doc,
            view,
            h(2.0),
            DVec2::ZERO,
            ax,
            &mut state,
            &mut sel,
            &[],
            0.1,
        )
        .unwrap();
        assert_eq!(chain(&doc).1.points().count(), 2);
    }

    #[test]
    fn new_doors_and_windows_are_tagged_in_their_plans() {
        let m = creabim_core::starter::starter_house();
        let openings = m
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Opening(o) if o.is_joinery()))
            .count();
        let tags = |m: &creabim_core::Model| {
            m.iter()
                .filter(|e| matches!(&e.kind, ElementKind::Tag(_)))
                .count()
        };
        let before = tags(&m);
        let tagged = with_opening_tags(m);
        assert!(
            tags(&tagged) >= before + openings.min(1),
            "{}",
            tags(&tagged)
        );
        // every door and window has a tag in a plan
        for e in tagged.iter() {
            if matches!(&e.kind, ElementKind::Opening(o) if o.is_joinery()) {
                assert!(
                    tagged
                        .iter()
                        .any(|t| matches!(&t.kind, ElementKind::Tag(t) if t.host == e.id)),
                    "{} untagged",
                    e.name
                );
            }
        }
        // running it again adds none
        let again = with_opening_tags(tagged.clone());
        assert_eq!(tags(&again), tags(&tagged));
    }

    #[test]
    fn window_marks_stand_outside_the_house() {
        // the middle is now the level's walls' (not the drawn plan's, which
        // took ~250 ms a door or window): marks still go outside
        let m = with_opening_tags(creabim_core::sample::sample_house());
        let mut n = 0;
        for e in m.iter() {
            let ElementKind::Tag(t) = &e.kind else {
                continue;
            };
            let Some(ElementKind::Opening(o)) = m.get(t.host).map(|h| &h.kind) else {
                continue;
            };
            if o.kind != OpeningKind::Window
                || !matches!(m.get(t.view).map(|v| &v.kind), Some(ElementKind::View(v)) if matches!(v.kind, ViewKind::Plan { .. }))
            {
                continue;
            }
            let c = creabim_geom::annotate::centre(&m, t.host)
                .unwrap()
                .truncate();
            let at = c + t.offset;
            // the sample house is 10 × 6 m from the origin
            assert!(
                at.x < 0.0 || at.x > 10.0 || at.y < 0.0 || at.y > 6.0,
                "{at:?} inside"
            );
            n += 1;
        }
        assert!(n > 0);
    }
}

#[cfg(test)]
mod tests {
    /// A section drawn in a VZT plan is a VZT section: its ducts over the
    /// blind building, marked only in the VZT plans (George 2026-11-27).
    #[test]
    fn a_section_drawn_in_a_trade_plan_is_that_trades() {
        use creabim_core::viewmodes::{DisplayMode, Purpose, Trade};
        let mut doc = creabim_core::Document::from_model(creabim_core::starter::starter_house());
        let plan = doc
            .model()
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::View(v) if matches!(v.kind, ViewKind::Plan { .. })))
            .unwrap()
            .clone();
        let mut vzt = plan.clone();
        if let ElementKind::View(v) = &mut vzt.kind {
            Purpose::Trade(Trade::Ventilation).apply(v);
        }
        doc.commit(Transaction::new("vzt").replace(plan.clone(), vzt))
            .unwrap();
        let mut sel = crate::selection::Selection::default();
        let purpose = super::structural_view(&doc, Some(plan.id));
        super::add_section_view(
            &mut doc,
            DVec2::ZERO,
            DVec2::X * 5.0,
            true,
            purpose,
            &mut sel,
        )
        .unwrap();
        let id = sel.all()[0];
        let Some(ElementKind::View(v)) = doc.model().get(id).map(|e| &e.kind) else {
            panic!("no section");
        };
        assert_eq!(v.trade, Some(Trade::Ventilation));
        assert_eq!(DisplayMode::of(v), DisplayMode::Services);
        // its mark: in the VZT plan, not in the architecture one
        let ElementKind::View(p) = &doc.model().get(plan.id).unwrap().kind else {
            unreachable!()
        };
        assert!(creabim_geom::structural::shows_mark(doc.model(), id, p));
        let mut arch = p.clone();
        Purpose::Architecture.apply(&mut arch);
        assert!(!creabim_geom::structural::shows_mark(
            doc.model(),
            id,
            &arch
        ));
        // and the plans' drawings: the VZT plan marks it though its mode
        // hides the section marks, the architect's section it does not;
        // the ZTI plan marks neither (George 2026-12-06)
        let mut sel = crate::selection::Selection::default();
        super::add_section_view(
            &mut doc,
            DVec2::Y * 2.0,
            DVec2::new(5.0, 2.0),
            true,
            Some(Purpose::Architecture),
            &mut sel,
        )
        .unwrap();
        let arch_section = sel.all()[0];
        let marks = |doc: &creabim_core::Document, plan: ElementId| {
            let d = creabim_geom::section::view_drawing(doc.model(), plan).unwrap();
            (
                d.items.iter().any(|it| it.id() == id),
                d.items.iter().any(|it| it.id() == arch_section),
            )
        };
        assert_eq!(marks(&doc, plan.id), (true, false));
        let mut zti = doc.model().get(plan.id).unwrap().clone();
        if let ElementKind::View(v) = &mut zti.kind {
            Purpose::Trade(Trade::Plumbing).apply(v);
        }
        let was = doc.model().get(plan.id).unwrap().clone();
        doc.commit(Transaction::new("zti").replace(was, zti))
            .unwrap();
        assert_eq!(marks(&doc, plan.id), (false, false));
        let mut a = doc.model().get(plan.id).unwrap().clone();
        if let ElementKind::View(v) = &mut a.kind {
            Purpose::Architecture.apply(v);
        }
        let was = doc.model().get(plan.id).unwrap().clone();
        doc.commit(Transaction::new("asr").replace(was, a)).unwrap();
        assert_eq!(marks(&doc, plan.id), (false, true));
    }

    /// Two areas showing the same plan, side by side, share the drag; a
    /// drag started in one goes on every frame until the button is let go
    /// (the owner's MU16 report: in plan the drag only moved at the press
    /// and the release, because the other area ended it after one frame).
    #[test]
    fn a_drag_in_one_of_two_plan_areas_follows_the_pointer() {
        use eframe::egui::{Pos2, Rect};
        crate::units::set(creabim_core::Units::metric());
        let mut doc = creabim_core::Document::from_model(creabim_core::starter::starter_house());
        let (view, level) = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) if e.name == "Ground Floor plan" => match v.kind {
                    ViewKind::Plan { level, .. } => Some((e.id, level)),
                    _ => None,
                },
                _ => None,
            })
            .unwrap();
        let wall = creabim_core::Element::new(
            "Probe",
            ElementKind::Wall(creabim_core::Wall::new(
                level,
                DVec2::new(30.0, 0.0),
                DVec2::new(34.0, 0.0),
                0.2,
                3.0,
            )),
        );
        let id = wall.id;
        doc.commit(creabim_core::Transaction::new("probe").insert(wall))
            .unwrap();
        let ctx = egui::Context::default();
        let mut state = PlanState::default();
        state.cameras.insert(view, (DVec2::new(32.0, 1.5), 100.0));
        let mut sel = crate::selection::Selection::default();
        sel.only(id);
        let left = Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 800.0));
        let right = Rect::from_min_size(Pos2::new(1000.0, 0.0), egui::vec2(1000.0, 800.0));
        let xf = Xf {
            rect: left,
            center: DVec2::new(32.0, 1.5),
            scale: 100.0,
            turn: 0.0,
        };
        let end = xf.to_screen(DVec2::new(34.0, 0.0));
        let mut t = 0.0;
        let mut frame = |events: Vec<egui::Event>,
                         doc: &mut creabim_core::Document,
                         state: &mut PlanState,
                         sel: &mut crate::selection::Selection| {
            t += 1.0 / 60.0;
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(2000.0, 800.0))),
                events,
                time: Some(t),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                for (i, rect) in [left, right].into_iter().enumerate() {
                    ui.push_id(("area", i), |ui| {
                        let d = creabim_geom::section::view_drawing_with(doc.model(), view, false)
                            .unwrap();
                        let style = PaneStyle {
                            background: None,
                            decorations: false,
                            camera: None,
                            scale: 50.0,
                        };
                        show(
                            ui,
                            rect,
                            doc,
                            view,
                            PaneKind::Plan { level },
                            &d,
                            state,
                            sel,
                            style,
                        );
                    });
                }
            });
            out.textures_delta.clear();
        };
        let length = |doc: &creabim_core::Document| match &doc.model().get(id).unwrap().kind {
            ElementKind::Wall(w) => w.length(),
            _ => 0.0,
        };
        frame(
            vec![egui::Event::PointerMoved(end)],
            &mut doc,
            &mut state,
            &mut sel,
        );
        frame(
            vec![egui::Event::PointerMoved(end)],
            &mut doc,
            &mut state,
            &mut sel,
        );
        frame(
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            }],
            &mut doc,
            &mut state,
            &mut sel,
        );
        let mut seen = std::collections::BTreeSet::new();
        for dx in 1..=40 {
            let p = end + egui::vec2(dx as f32, 0.0);
            frame(
                vec![egui::Event::PointerMoved(p)],
                &mut doc,
                &mut state,
                &mut sel,
            );
            seen.insert((length(&doc) * 1e4).round() as i64);
        }
        // free (grid snap off by default): a new length nearly every pixel
        assert!(
            seen.len() > 30,
            "the wall took only {} lengths over 40 px",
            seen.len()
        );
        assert!(
            (length(&doc) - 4.4).abs() < 0.02,
            "ended at {}",
            length(&doc)
        );
    }

    /// A grip sliding along its line stops where an edge crosses its path:
    /// a wall's end dragged up to another wall's face stops on the face
    /// (the owner's MU16 report: a wall's base wouldn't stop on a slab's
    /// top in a section; only corners and middles caught a sliding grip).
    #[test]
    fn a_sliding_grip_stops_on_an_edge_across_its_path() {
        use eframe::egui::{Pos2, Rect};
        crate::units::set(creabim_core::Units::metric());
        let mut doc = creabim_core::Document::from_model(creabim_core::starter::starter_house());
        let (view, level) = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) if e.name == "Ground Floor plan" => match v.kind {
                    ViewKind::Plan { level, .. } => Some((e.id, level)),
                    _ => None,
                },
                _ => None,
            })
            .unwrap();
        let wall = |a: DVec2, b: DVec2| {
            creabim_core::Element::new(
                "Probe",
                ElementKind::Wall(creabim_core::Wall::new(level, a, b, 0.2, 3.0)),
            )
        };
        let probe = wall(DVec2::new(30.0, 0.0), DVec2::new(34.0, 0.0));
        let id = probe.id;
        // a long parallel wall, its near face at y = 0.9, its corners far
        let across = wall(DVec2::new(20.0, 1.0), DVec2::new(45.0, 1.0));
        doc.commit(
            creabim_core::Transaction::new("probe")
                .insert(probe)
                .insert(across),
        )
        .unwrap();
        let ctx = egui::Context::default();
        let mut state = PlanState::default();
        state.cameras.insert(view, (DVec2::new(33.0, 0.5), 100.0));
        let mut sel = crate::selection::Selection::default();
        sel.only(id);
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 800.0));
        let xf = Xf {
            rect,
            center: DVec2::new(33.0, 0.5),
            scale: 100.0,
            turn: 0.0,
        };
        let mut t = 0.0;
        let mut frame = |events: Vec<egui::Event>,
                         doc: &mut creabim_core::Document,
                         state: &mut PlanState,
                         sel: &mut crate::selection::Selection| {
            t += 1.0 / 60.0;
            let raw = egui::RawInput {
                screen_rect: Some(rect),
                events,
                time: Some(t),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                let d = creabim_geom::section::view_drawing_with(doc.model(), view, false).unwrap();
                let style = PaneStyle {
                    background: None,
                    decorations: false,
                    camera: None,
                    scale: 50.0,
                };
                show(
                    ui,
                    rect,
                    doc,
                    view,
                    PaneKind::Plan { level },
                    &d,
                    state,
                    sel,
                    style,
                );
            });
            out.textures_delta.clear();
        };
        // the probe's face (y = 0.1) slides square to the wall
        let face = xf.to_screen(DVec2::new(32.0, 0.1));
        frame(
            vec![egui::Event::PointerMoved(face)],
            &mut doc,
            &mut state,
            &mut sel,
        );
        frame(
            vec![egui::Event::PointerMoved(face)],
            &mut doc,
            &mut state,
            &mut sel,
        );
        frame(
            vec![egui::Event::PointerButton {
                pos: face,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            }],
            &mut doc,
            &mut state,
            &mut sel,
        );
        // to 2.7 px past the other wall's face at y = 0.9
        let target = xf.to_screen(DVec2::new(32.0, 0.927));
        for k in 1..=10 {
            let p = face + (target - face) * (k as f32 / 10.0);
            frame(
                vec![egui::Event::PointerMoved(p)],
                &mut doc,
                &mut state,
                &mut sel,
            );
        }
        let (start, end, t) = match &doc.model().get(id).unwrap().kind {
            ElementKind::Wall(w) => (w.start, w.end, w.thickness),
            _ => unreachable!(),
        };
        // the dragged face, whichever way the wall grew, is on y = 0.9
        let mid = (start + end) / 2.0;
        let face_y = mid.y + t / 2.0;
        assert!(
            (face_y - 0.9).abs() < 1e-6,
            "the face is at y = {face_y} (thickness {t}), not on the other wall's face at 0.9"
        );
    }

    #[test]
    fn guide_lines_go_when_nothing_uses_them() {
        let view = ElementId::new();
        let edge = snaps::Reference::Edge {
            a: DVec3::ZERO,
            b: DVec3::X,
            arc: None,
        };
        let mut state = PlanState::default();
        rest_reference(&mut state, view, Some(edge), 0.0, false);
        assert!(rest_reference(&mut state, view, Some(edge), 1.0, false).is_some());
        fade_references(&mut state, view, 2.0, false);
        assert_eq!(state.refs[&view].len(), 1);
        // a snap following them keeps them
        fade_references(&mut state, view, 6.5, true);
        fade_references(&mut state, view, 10.0, false);
        assert_eq!(state.refs[&view].len(), 1);
        fade_references(&mut state, view, 6.5 + REF_FADE + 0.1, false);
        assert!(!state.refs.contains_key(&view));
    }

    #[test]
    fn resting_after_an_align_click_keeps_its_message() {
        let view = ElementId::new();
        let edge = snaps::Reference::Edge {
            a: DVec3::ZERO,
            b: DVec3::X,
            arc: None,
        };
        // resting on an edge makes guides from it, with a message
        let mut state = PlanState::default();
        assert!(rest_reference(&mut state, view, Some(edge), 0.0, false).is_none());
        assert!(rest_reference(&mut state, view, Some(edge), 1.0, false).is_some());
        // but not right after the Align tool clicked it
        let mut state = PlanState::default();
        click_is_not_a_rest(&mut state, Tool::Align, true, Some(edge), 0.0);
        assert!(rest_reference(&mut state, view, Some(edge), 0.0, false).is_none());
        assert!(rest_reference(&mut state, view, Some(edge), 5.0, false).is_none());
        assert!(state.refs.get(&view).is_none_or(|r| r.is_empty()));
        // other tools still rest where they clicked
        let mut state = PlanState::default();
        click_is_not_a_rest(&mut state, Tool::Wall, true, Some(edge), 0.0);
        assert!(rest_reference(&mut state, view, Some(edge), 0.0, false).is_none());
        assert!(rest_reference(&mut state, view, Some(edge), 1.0, false).is_some());
    }

    use super::*;

    /// A map's parcel boundary (a DXF in S-JTSK, brought to the origin as
    /// a map is) picked to turn north by: found among dense contours.
    #[test]
    fn a_line_of_a_maps_drawing_is_found_to_turn_north_by() {
        let mut doc = creabim_core::Document::from_model(creabim_core::starter::starter_house());
        let view = doc
            .model()
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::View(v) if matches!(v.kind, creabim_core::ViewKind::Plan { .. })))
            .unwrap()
            .id;
        // the boundary from (-547400, -1253330) to (-547380, -1253290),
        // and 3000 short contour pieces round it
        let mut dxf = String::from("0\nSECTION\n2\nENTITIES\n");
        let mut line = |layer: &str, a: (f64, f64), b: (f64, f64)| {
            dxf.push_str(&format!(
                "0\nLINE\n8\n{layer}\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n",
                a.0, a.1, b.0, b.1
            ));
        };
        line(
            "KN_HRANICE",
            (-547400.0, -1253330.0),
            (-547380.0, -1253290.0),
        );
        for k in 0..3000 {
            let x = -547420.5 + (k % 60) as f64;
            let y = -1253340.0 + (k / 60) as f64;
            line("VRSTEVNICE", (x, y), (x + 0.3, y + 0.1));
        }
        dxf.push_str("0\nENDSEC\n0\nEOF\n");
        let path = std::env::temp_dir().join(format!("creabim-north-{}.dxf", std::process::id()));
        std::fs::write(&path, dxf).unwrap();
        let source = creabim_core::RefSource::Dxf {
            path: path.to_string_lossy().into_owned(),
            unit: Some(1.0),
        };
        let shown = crate::trace::read(doc.model(), &source);
        let b = crate::trace::bounds_of(&source, &shown).unwrap();
        let mut r = creabim_core::Reference::new(source, vec![view]);
        r.in_place(b);
        r.over = true;
        let shift = DVec2::new(-547382.28, -1253318.85);
        r.at -= shift;
        doc.commit(
            creabim_core::Transaction::new("Map").insert(creabim_core::Element::new(
                "Site plan",
                ElementKind::Reference(r),
            )),
        )
        .unwrap();
        let mut state = PlanState::default();
        let plan = creabim_geom::PlanView { items: vec![] };
        // halfway along the boundary, a little off it
        let mid = DVec2::new(-547390.0, -1253310.0) - shift + DVec2::new(0.05, 0.0);
        let (a, b) = line_at(&mut state, doc.model(), view, &plan, mid, 0.3).expect("the boundary");
        let d = (b - a).normalize();
        assert!(
            (d.x.abs() - (20.0f64 / 44.72136).abs()).abs() < 1e-3,
            "{a} {b}"
        );
        let _ = std::fs::remove_file(&path);
    }

    /// Drive a plan pane with pointer events, frame by frame.
    fn drive_box(kind_section: bool, decorations: bool, two: bool) -> usize {
        let m = creabim_core::starter::starter_house();
        let (view, kind) = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) if !kind_section && e.name == "Ground Floor plan" => {
                    Some((e.id, pane_kind(v)))
                }
                ElementKind::View(v) if kind_section && e.name == "Section A-A" => {
                    Some((e.id, pane_kind(v)))
                }
                _ => None,
            })
            .unwrap();
        let mut doc = creabim_core::Document::from_model(m);
        let ctx = egui::Context::default();
        let mut state = PlanState::default();
        let mut sel = crate::selection::Selection::default();
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 900.0));
        let d = creabim_geom::section::view_drawing_with(doc.model(), view, false).unwrap();
        let mut t = 0.0;
        let mut frame = |events: Vec<egui::Event>,
                         doc: &mut creabim_core::Document,
                         state: &mut PlanState,
                         sel: &mut crate::selection::Selection| {
            t += 1.0 / 60.0;
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(2400.0, 900.0))),
                events,
                time: Some(t),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                let style = PaneStyle {
                    background: None,
                    decorations,
                    camera: None,
                    scale: 50.0,
                };
                ui.push_id(("area", 0), |ui| {
                    show(ui, rect, doc, view, kind, &d, state, sel, style)
                });
                // a second area showing the same view, beside it (MU21)
                if two {
                    let other = rect.translate(egui::vec2(rect.width(), 0.0));
                    ui.push_id(("area", 1), |ui| {
                        show(ui, other, doc, view, kind, &d, state, sel, style)
                    });
                }
            });
            out.textures_delta.clear();
        };
        // over the middle of the drawing, then a drag of 300 x 200 px
        let a = Pos2::new(700.0, 550.0);
        let b = Pos2::new(400.0, 350.0);
        for e in [
            vec![egui::Event::PointerMoved(a)],
            vec![egui::Event::PointerMoved(a)],
            vec![egui::Event::PointerButton {
                pos: a,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            }],
        ] {
            frame(e, &mut doc, &mut state, &mut sel);
        }
        for k in 1..=10 {
            let p = a + (b - a) * (k as f32 / 10.0);
            frame(
                vec![egui::Event::PointerMoved(p)],
                &mut doc,
                &mut state,
                &mut sel,
            );
        }
        frame(
            vec![egui::Event::PointerButton {
                pos: b,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
            &mut doc,
            &mut state,
            &mut sel,
        );
        frame(
            vec![egui::Event::PointerMoved(b)],
            &mut doc,
            &mut state,
            &mut sel,
        );
        sel.len()
    }

    #[test]
    fn a_left_drag_on_a_plan_with_nothing_selected_selects_with_a_box() {
        assert!(
            drive_box(false, false, false) > 0,
            "the box took nothing in the plan"
        );
        assert!(drive_box(false, true, false) > 0, "with decorations");
        assert!(drive_box(true, true, false) > 0, "in a section");
        // two areas showing the same plan: the other one used to end the
        // box the moment it started (MU21)
        assert!(
            drive_box(false, true, true) > 0,
            "with a second area on the same plan"
        );
    }

    #[test]
    fn a_crop_box_shows_as_its_footprint_in_a_plan_and_its_extent_in_a_section() {
        let m = creabim_core::sample::sample_house();
        let views: Vec<(ElementId, bool)> = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::View(v) => match v.kind {
                    creabim_core::ViewKind::Plan { .. } => Some((e.id, true)),
                    creabim_core::ViewKind::Section { .. } => Some((e.id, false)),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let crop = creabim_core::CropBox {
            view: None,
            min: DVec3::new(1.0, 2.0, 0.5),
            max: DVec3::new(4.0, 6.0, 3.0),
            scope: Default::default(),
            enabled: true,
            frame_hidden: false,
            except: vec![],
            outside: Default::default(),
        };
        let e = creabim_core::Element::new("Crop", ElementKind::CropBox(crop));
        let id = e.id;
        let mut doc = Document::from_model(m);
        doc.commit(Transaction::new("crop").insert(e)).unwrap();
        let plan = views.iter().find(|v| v.1).unwrap().0;
        let r = crop_rects(doc.model(), plan);
        let (_, lo, hi) = r.iter().find(|r| r.0 == id).unwrap();
        assert_eq!((*lo, *hi), (DVec2::new(1.0, 2.0), DVec2::new(4.0, 6.0)));
        let section = views.iter().find(|v| !v.1).unwrap().0;
        let (_, lo, hi) = crop_rects(doc.model(), section)
            .into_iter()
            .find(|r| r.0 == id)
            .unwrap();
        assert!(
            (lo.y - 0.5).abs() < 1e-9 && (hi.y - 3.0).abs() < 1e-9,
            "{lo} {hi}"
        );
    }
    use creabim_core::{EditMesh, FreeMesh};

    #[test]
    fn a_view_marks_parts_are_traced_not_boxed() {
        // every part of a bubble with its wedge is traced by a hover
        let id = ElementId::new();
        let items =
            creabim_geom::markers::bubble(id, DVec2::ZERO, "A", "A-201", Some(DVec2::X), 0.05);
        assert!(items.len() >= 4);
        for it in &items {
            assert!(is_mark(it), "{it:?} would be washed, not traced");
        }
        // a wall's cut linework and fill are not marks
        let wall = PlanItem::Line {
            id,
            pen: Pen::Cut,
            a: DVec2::ZERO,
            b: DVec2::X,
        };
        assert!(!is_mark(&wall));
    }

    #[test]
    fn a_click_in_a_niche_takes_the_niche_before_the_room() {
        let (room, niche) = (ElementId::new(), ElementId::new());
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| {
            vec![
                DVec2::new(x0, y0),
                DVec2::new(x1, y0),
                DVec2::new(x1, y1),
                DVec2::new(x0, y1),
            ]
        };
        // the room drawn after the niche, so first in the old order
        let items = vec![
            PlanItem::Room {
                id: niche,
                points: rect(1.0, -0.15, 2.0, 0.0),
                rgb: None,
            },
            PlanItem::Room {
                id: room,
                points: rect(-1.0, -4.0, 5.0, 0.5),
                rgb: None,
            },
        ];
        assert_eq!(
            hit_all(&items, DVec2::new(1.5, -0.07), 0.01, 0.01),
            [niche, room]
        );
        assert_eq!(
            hit_test(&items, DVec2::new(3.0, -1.0), 0.01, 0.01),
            Some(room)
        );
        // below the cut: dashed in the wall's fill, the niche before the wall
        let wall = ElementId::new();
        let items = vec![
            PlanItem::Fill {
                id: wall,
                points: rect(0.0, -0.2, 5.0, 0.2),
                hatch: creabim_geom::plan::Hatch::Solid,
                rgb: None,
            },
            PlanItem::Room {
                id: niche,
                points: rect(1.0, -0.2, 2.0, -0.05),
                rgb: None,
            },
            PlanItem::Line {
                id: niche,
                pen: Pen::Hidden,
                a: DVec2::new(1.0, -0.05),
                b: DVec2::new(2.0, -0.05),
            },
        ];
        assert_eq!(
            hit_all(&items, DVec2::new(1.5, -0.12), 0.01, 0.01),
            [niche, wall]
        );
        assert_eq!(
            hit_test(&items, DVec2::new(3.0, 0.0), 0.01, 0.01),
            Some(wall)
        );
    }

    #[test]
    fn a_click_in_a_doors_opening_takes_the_door_not_the_footing_below() {
        let (door, footing) = (ElementId::new(), ElementId::new());
        let items = vec![
            PlanItem::Line {
                id: footing,
                pen: Pen::Hidden,
                a: DVec2::new(-3.0, 0.0),
                b: DVec2::new(3.0, 0.0),
            },
            PlanItem::Line {
                id: door,
                pen: Pen::Symbol,
                a: DVec2::new(0.0, 0.0),
                b: DVec2::new(0.0, 0.9),
            },
            PlanItem::Arc {
                id: door,
                pen: Pen::Symbol,
                center: DVec2::ZERO,
                radius: 0.9,
                start: 0.0,
                end: std::f64::consts::FRAC_PI_2,
            },
        ];
        let hits = hit_all(&items, DVec2::new(0.45, 0.0), 0.05, 0.05);
        assert_eq!(hits, [door, footing]);
        // away from the door the footing is still picked
        assert_eq!(
            hit_test(&items, DVec2::new(2.0, 0.0), 0.05, 0.05),
            Some(footing)
        );
    }

    #[test]
    fn a_bracing_rod_is_drawn_in_an_elevation_on_the_posts_seen() {
        use creabim_core::framing::{self, Framing, Role};
        let m = creabim_services::steelframe::bosaniho_shelter();
        let mut doc = Document::from_model(m);
        let find = |doc: &Document, role: Role, at: DVec2, z: Option<f64>| {
            doc.model()
                .iter()
                .find(|e| {
                    framing::of(e).is_some_and(|f| f.role == role)
                        && framing::axis(doc.model(), e).is_some_and(|(a, b)| {
                            let mid = (a + b) / 2.0;
                            match z {
                                None => a.truncate().distance(at) < 0.01,
                                Some(z) => {
                                    mid.truncate().distance(at) < 0.8 && (mid.z - z).abs() < 0.1
                                }
                            }
                        })
                })
                .map(|e| e.id)
                .unwrap()
        };
        // the front wall (y = 0) seen from the front, looking to +y
        let (start, end) = (DVec2::new(-1.0, -2.0), DVec2::new(7.0, -2.0));
        let post = find(&doc, Role::SteelColumn, DVec2::new(1.375, 0.0), None);
        let ring = find(&doc, Role::SteelBeam, DVec2::new(2.75, 0.0), Some(2.15));
        let mut state = PlanState::default();
        let mut rod = Framing::new(Role::BracingRod);
        rod.section = "Ø 10".into();
        state.members.framing = Some(rod);
        let mut sel = Selection::default();
        let before = doc.model().iter().count();
        // the post's foot, then the ring beam over the next post
        let (a, b) = (DVec2::new(2.375, 0.0), DVec2::new(3.75, 2.19));
        section_tool(
            &mut doc,
            start,
            end,
            Tool::Beam,
            a,
            Some(post),
            &mut state,
            &mut sel,
        )
        .unwrap();
        section_tool(
            &mut doc,
            start,
            end,
            Tool::Beam,
            b,
            Some(ring),
            &mut state,
            &mut sel,
        )
        .unwrap();
        assert!(doc.model().iter().count() > before, "{:?}", state.status);
        let e = doc
            .model()
            .iter()
            .filter(|e| framing::of(e).is_some_and(|f| f.role == Role::BracingRod))
            .find(|e| {
                framing::axis(doc.model(), e).is_some_and(|(p, q)| {
                    // on the frame's nodes (the post's head 1 mm under the ring)
                    p.distance(DVec3::new(1.375, 0.0, 0.0)) < 2e-3
                        && q.distance(DVec3::new(2.75, 0.0, 2.19)) < 2e-3
                })
            });
        let all: Vec<_> = doc
            .model()
            .iter()
            .filter(|e| framing::of(e).is_some_and(|f| f.role == Role::BracingRod))
            .filter_map(|e| framing::axis(doc.model(), e))
            .collect();
        assert!(e.is_some(), "{all:?}");
    }

    #[test]
    fn tools_draw_new_elements_as_their_type() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let (tx, ids) = creabim_core::types::add_starters(doc.model());
        doc.commit(tx).unwrap();
        let level = doc.model().levels().next().unwrap().0.id;
        let storefront = ids[5];
        let window = ids[9];
        let mut state = PlanState::default();
        state
            .types
            .insert(creabim_core::TypeCategory::Wall, storefront);
        state
            .types
            .insert(creabim_core::TypeCategory::Window, window);
        let mut sel = Selection::default();
        let (a, b) = (DVec2::new(0.0, -3.0), DVec2::new(6.0, -3.0));
        plan_click(&mut doc, level, Tool::Wall, a, &mut state, &mut sel).unwrap();
        plan_click(&mut doc, level, Tool::Wall, b, &mut state, &mut sel).unwrap();
        let wall = sel.active.unwrap();
        let e = doc.model().get(wall).unwrap();
        assert_eq!(e.of_type.as_ref().map(|r| r.id), Some(storefront));
        let ElementKind::Wall(w) = &e.kind else {
            panic!()
        };
        assert!(w.curtain.is_some(), "drawn as a curtain wall");
        // a window clicked into a plain wall takes its type's size
        let mut sel = Selection::default();
        plan_click(
            &mut doc,
            level,
            Tool::Window,
            DVec2::new(5.0, 6.0),
            &mut state,
            &mut sel,
        )
        .unwrap();
        let e = doc.model().get(sel.active.unwrap()).unwrap();
        assert_eq!(e.of_type.as_ref().map(|r| r.id), Some(window));
        // and the opening tool cuts a bare hole, with no type
        let mut sel = Selection::default();
        plan_click(
            &mut doc,
            level,
            Tool::Opening,
            DVec2::new(10.0, 4.5),
            &mut state,
            &mut sel,
        )
        .unwrap();
        let e = doc.model().get(sel.active.unwrap()).unwrap();
        assert!(matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Hole));
        assert!(e.of_type.is_none());
    }

    /// An outline of a kind of surface drawn in a site plan is picked by a
    /// click on its line and by a box, is not printed, and its line wins
    /// over a paved area's fill it runs on (George 2026-12-16: "čo som
    /// definoval druh povrchu, neviem to vybrať a upraviť").
    #[test]
    fn a_surface_outline_is_picked_by_click_and_box_but_not_printed() {
        use creabim_core::{Element, Sketch, Transaction, Workplane};
        let mut m = creabim_core::starter::starter_house();
        let site = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v)
                    if matches!(v.kind, ViewKind::Plan { .. }) && !v.ceiling_plan =>
                {
                    Some(e.id)
                }
                _ => None,
            })
            .unwrap();
        let before = m.get(site).unwrap().clone();
        let mut after = before.clone();
        if let ElementKind::View(v) = &mut after.kind {
            v.graphics.range.from_above = true;
            v.graphics.range.footprint = true;
        }
        Transaction::new("site")
            .replace(before, after)
            .apply(&mut m)
            .unwrap();
        let ring = vec![
            DVec2::new(-27.0, -35.0),
            DVec2::new(-24.0, -35.0),
            DVec2::new(-24.0, -25.0),
            DVec2::new(-27.0, -25.0),
        ];
        let mut sk = Sketch::polyline(None, Workplane::ground(0.0), ring, true);
        sk.view = Some(site);
        sk.surface = Some(creabim_core::utility::GroundSurface {
            kind: creabim_core::utility::SurfaceKind::GreenStrip,
            note: String::new(),
            fire_access: None,
            turning: None,
        });
        let e = Element::new("Sketch", ElementKind::Sketch(sk));
        let id = e.id;
        Transaction::new("t").insert(e).apply(&mut m).unwrap();
        let items = creabim_geom::section::view_drawing(&m, site).unwrap().items;
        let mine: Vec<&PlanItem> = items.iter().filter(|i| i.id() == id).collect();
        assert_eq!(mine.len(), 4, "{mine:?}");
        assert!(mine.iter().all(|i| matches!(
            i,
            PlanItem::Line {
                pen: creabim_geom::plan::Pen::Working,
                ..
            }
        )));
        // a click on its edge, a box round it
        assert_eq!(
            hit_all(&items, DVec2::new(-25.5, -35.01), 0.05, 0.05).first(),
            Some(&id)
        );
        assert!(mine
            .iter()
            .all(|i| !creabim_geom::plan::is_underlay(i) && i.bounds().is_some()));
        let doc = creabim_core::Document::from_model(m);
        assert!(box_selectable(&doc, id));
        // over a fill, its line still goes first
        let mut with_fill = items.clone();
        with_fill.push(PlanItem::Fill {
            id: ElementId::new(),
            points: vec![
                DVec2::new(-30.0, -40.0),
                DVec2::new(-20.0, -40.0),
                DVec2::new(-20.0, -20.0),
                DVec2::new(-30.0, -20.0),
            ],
            hatch: creabim_geom::plan::Hatch::Solid,
            rgb: None,
        });
        assert_eq!(
            hit_all(&with_fill, DVec2::new(-25.5, -35.01), 0.05, 0.05).first(),
            Some(&id)
        );
    }

    /// A ceiling shows in a floor plan, its outline over the cut, and a
    /// click just inside it picks it (George 2026-11-21: "podhľad neviem
    /// zachytiť v pôdoryse 1. NP").
    #[test]
    fn a_ceiling_is_drawn_and_picked_in_a_floor_plan() {
        let m = creabim_core::starter::starter_house();
        let (cid, outline, level) = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Ceiling(c) => Some((e.id, c.outline(&m)?, c.level)),
                _ => None,
            })
            .expect("a ceiling");
        let view = m
            .iter()
            .find(|e| {
                matches!(&e.kind, ElementKind::View(v)
                    if matches!(v.kind, ViewKind::Plan { level: l, .. } if l == level) && !v.ceiling_plan)
            })
            .unwrap()
            .id;
        let items = creabim_geom::section::view_drawing(&m, view).unwrap().items;
        assert!(items.iter().any(|i| matches!(i,
            PlanItem::Line { id, pen: creabim_geom::plan::Pen::Overhead, .. } if *id == cid)));
        // 2 cm in from the middle of its first edge
        let c = outline.iter().copied().sum::<DVec2>() / outline.len() as f64;
        let mid = (outline[0] + outline[1]) / 2.0;
        let p = mid + (c - mid).normalize() * 0.02;
        assert!(hit_all(&items, p, 0.05, 0.05).contains(&cid));
    }

    /// The Penetration tool's hole is drawn in plan as PilonDesigner's
    /// prestup: outline, cross and a label "P 300×300 sp. 1 000".
    #[test]
    fn a_penetration_shows_its_cross_and_label_in_plan() {
        let m = creabim_core::sample::sample_house();
        let (wall, level) = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Wall(w) if w.length() > 4.0 && w.curtain.is_none() => {
                    Some((e.id, w.level))
                }
                _ => None,
            })
            .unwrap();
        let mut ids = vec![];
        let mut tx = creabim_core::Transaction::new("t");
        for (off, sill) in [(0.5, 1.0), (1.5, 2.2), (2.5, 0.3)] {
            let e = creabim_core::Element::new(
                "Penetration",
                ElementKind::Opening(creabim_core::Opening {
                    niche_depth: None,
                    head: None,
                    garage: None,
                    host: wall,
                    kind: OpeningKind::Hole,
                    offset: off,
                    sill,
                    width: 0.3,
                    height: 0.3,
                    material: None,
                    frame: Default::default(),
                    flip_hand: false,
                    flip_facing: false,
                    no_outer_sill: false,
                    no_inner_sill: false,
                    threshold: false,
                    threshold_material: None,
                    penetration: None,
                    setback: None,
                    reveal: None,
                    division: None,
                    door: None,
                    texts: None,
                    performance: None,
                }),
            );
            ids.push(e.id);
            tx = tx.insert(e);
        }
        let mut doc = Document::from_model(m);
        doc.commit(tx).unwrap();
        let m = doc.model();
        let view = m
            .iter()
            .find(|e| {
                matches!(&e.kind, ElementKind::View(v)
                    if matches!(v.kind, ViewKind::Plan { level: l, .. } if l == level) && !v.ceiling_plan)
            })
            .unwrap()
            .id;
        let items = creabim_geom::section::view_drawing(m, view).unwrap().items;
        use creabim_geom::plan::Pen;
        // cut: solid; above the cut: dash and two dots; below: dashed
        for (id, pen) in ids.iter().zip([Pen::Symbol, Pen::Overhead, Pen::Hidden]) {
            let n = items
                .iter()
                .filter(
                    |i| matches!(i, PlanItem::Line { id: x, pen: p, .. } if x == id && *p == pen),
                )
                .count();
            assert!(n >= 2, "{pen:?}: its cross");
            assert!(items
                .iter()
                .any(|i| matches!(i, PlanItem::Text { id: x, text, .. }
                if x == id && text.starts_with("P 300×300 sp. "))));
        }
    }

    /// The Penetration tool off a wall goes into the floor slab, or (set
    /// so) the ceiling slab over the storey: PilonDesigner's marks, solid
    /// in the floor, a dash and two dots and "(strop)" in the ceiling.
    #[test]
    fn a_window_is_placed_with_the_head_the_bar_says() {
        use creabim_core::headshape::HeadKind;
        let m = creabim_core::sample::sample_house();
        let wall = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Wall(w) if w.length() > 4.0 => Some(w.clone()),
                _ => None,
            })
            .unwrap();
        let mut doc = Document::from_model(m);
        let mut state = PlanState::default();
        state.members.window = [0.4, 0.6, 0.9];
        state.members.head = Some(HeadKind::Round);
        let mut sel = Selection::default();
        let at = wall.start + wall.direction() * (wall.length() / 2.0);
        place_opening(&mut doc, wall.level, at, Tool::Window, &state, &mut sel).unwrap();
        let id = sel.active.unwrap();
        let ElementKind::Opening(o) = &doc.model().get(id).unwrap().kind else {
            panic!("no opening");
        };
        assert_eq!(o.head.map(|h| h.kind), Some(HeadKind::Round));
        assert!(o.area() < o.width * o.height - 0.01);
        // picked up again, the tool keeps the head
        let mut state = PlanState::default();
        crate::pickup::pick_up(&mut state, doc.model(), id).unwrap();
        assert_eq!(state.members.head, Some(HeadKind::Round));
    }

    #[test]
    fn a_garage_door_is_placed_picked_up_and_turned_back() {
        use creabim_core::garage::{self, GarageKind};
        let m = creabim_core::sample::sample_house();
        let wall = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Wall(w) if w.length() > 4.0 => Some(w.clone()),
                _ => None,
            })
            .unwrap();
        let mut doc = Document::from_model(m);
        let mut state = PlanState::default();
        state.members.garage = Some(GarageKind::Roller);
        state.members.garage_size = [0.8, 2.0, 0.0];
        // a head picked before is no matter to it
        state.members.head = Some(creabim_core::headshape::HeadKind::Slanted);
        let mut sel = Selection::default();
        let at = wall.start + wall.direction() * (wall.length() / 2.0);
        place_opening(&mut doc, wall.level, at, Tool::Door, &state, &mut sel).unwrap();
        let id = sel.active.unwrap();
        let ElementKind::Opening(o) = &doc.model().get(id).unwrap().kind else {
            panic!("no opening");
        };
        assert!(o.is_garage() && o.door.is_none() && o.head.is_none());
        assert_eq!((o.width, o.height), (0.8, 2.0));
        let mut again = PlanState::default();
        crate::pickup::pick_up(&mut again, doc.model(), id).unwrap();
        assert_eq!(again.members.garage, Some(GarageKind::Roller));
        assert_eq!(again.members.garage_size, [0.8, 2.0, 0.0]);
        // an ordinary door again has a leaf again
        let mut o = o.clone();
        o.garage = None;
        garage::settle(&mut o, true);
        assert!(o.door.is_some() && !o.is_garage());
    }

    #[test]
    fn a_penetration_shows_in_its_trades_drawings_and_the_architects() {
        use creabim_core::viewmodes::{DisplayMode, Trade};
        let m = creabim_core::starter::starter_house();
        let (plan, level) = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) if !v.ceiling_plan => match v.kind {
                    ViewKind::Plan { level, .. } => Some((e.id, level)),
                    _ => None,
                },
                _ => None,
            })
            .unwrap();
        let slab = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Slab(s) if s.level == level => Some(s.outline()),
                _ => None,
            })
            .unwrap();
        let c = slab.iter().copied().sum::<DVec2>() / slab.len() as f64;
        // a ZTI plan of the same storey
        let ElementKind::View(mut v) = m.get(plan).unwrap().kind.clone() else {
            panic!()
        };
        DisplayMode::Services.apply(&mut v);
        v.trade = Some(Trade::Plumbing);
        let zti = Element::new("1. NP ZTI", ElementKind::View(v.clone()));
        v.trade = Some(Trade::Heating);
        let vyk = Element::new("1. NP VYK", ElementKind::View(v));
        let mut doc = Document::from_model(m);
        let (zti, vyk) = {
            let ids = (zti.id, vyk.id);
            doc.commit(Transaction::new("v").insert(zti).insert(vyk))
                .unwrap();
            ids
        };
        let mut state = PlanState::default();
        state.members.hole_host = 2;
        let mut sel = Selection::default();
        // drawn in the ZTI plan: the plumbing's
        state.in_view = Some(zti);
        place_slab_penetration(&mut doc, level, c, &state, &mut sel).unwrap();
        let pz = sel.active.unwrap();
        // drawn in the architect's: no trade's
        state.in_view = Some(plan);
        place_slab_penetration(&mut doc, level, c + DVec2::new(0.6, 0.0), &state, &mut sel)
            .unwrap();
        let pa = sel.active.unwrap();
        let m = doc.model();
        let ElementKind::Shaft(s) = &m.get(pz).unwrap().kind else {
            panic!()
        };
        assert_eq!(s.penetration.as_ref().unwrap().trade, Some(Trade::Plumbing));
        let shows = |view: ElementId, id: ElementId| {
            creabim_geom::section::view_drawing(m, view)
                .unwrap()
                .items
                .iter()
                .any(|i| i.id() == id)
        };
        assert!(shows(plan, pz) && shows(plan, pa));
        assert!(shows(zti, pz) && !shows(zti, pa));
        assert!(!shows(vyk, pz) && !shows(vyk, pa));
    }

    #[test]
    fn a_penetration_goes_into_the_floor_or_the_ceiling_slab() {
        let m = creabim_core::starter::starter_house();
        let mut levels: Vec<(ElementId, f64)> =
            m.levels().map(|(e, l)| (e.id, l.elevation)).collect();
        levels.sort_by(|a, b| a.1.total_cmp(&b.1));
        // the lowest level with a slab and a level over it with one too
        let slab_on = |lv: ElementId| {
            m.iter().find_map(|e| match &e.kind {
                ElementKind::Slab(s) if s.level == lv => Some(s.clone()),
                _ => None,
            })
        };
        let (level, slab, up) = levels
            .windows(2)
            .find_map(|w| Some((w[0].0, slab_on(w[0].0)?, slab_on(w[1].0)?)))
            .expect("two storeys with slabs");
        // a point inside both slabs, away from walls
        let o = slab.outline();
        let c = o.iter().copied().sum::<DVec2>() / o.len() as f64;
        assert!(creabim_core::polygon::contains(&up.outline(), c));
        let mut doc = Document::from_model(m);
        let mut state = PlanState::default();
        state.members.hole_host = 2;
        let mut sel = Selection::default();
        place_slab_penetration(&mut doc, level, c, &state, &mut sel).unwrap();
        let floor = sel.active.unwrap();
        state.members.hole_host = 3;
        state.members.hole_round = true;
        place_slab_penetration(&mut doc, level, c + DVec2::new(0.6, 0.0), &state, &mut sel)
            .unwrap();
        let ceiling = sel.active.unwrap();
        assert_ne!(floor, ceiling);
        let m = doc.model();
        let view = m
            .iter()
            .find(|e| {
                matches!(&e.kind, ElementKind::View(v)
                    if matches!(v.kind, ViewKind::Plan { level: l, .. } if l == level) && !v.ceiling_plan)
            })
            .unwrap()
            .id;
        let items = creabim_geom::section::view_drawing(m, view).unwrap().items;
        use creabim_geom::plan::Pen;
        let lines = |id: ElementId, pen: Pen| {
            items
                .iter()
                .filter(
                    |i| matches!(i, PlanItem::Line { id: x, pen: p, .. } if *x == id && *p == pen),
                )
                .count()
        };
        // the floor's: 4 sides and the broken line's 2 pieces
        assert_eq!(lines(floor, Pen::Symbol), 6);
        // the ceiling's: a circle of 32 and the 2 pieces, over the cut
        assert_eq!(lines(ceiling, Pen::Overhead), 34);
        let text = |id: ElementId| {
            items.iter().find_map(|i| match i {
                PlanItem::Text { id: x, text, .. } if *x == id => Some(text.clone()),
                _ => None,
            })
        };
        assert_eq!(text(floor).as_deref(), Some("P 300×300"));
        assert_eq!(text(ceiling).as_deref(), Some("P Ø300 (strop)"));
        // and they cut their slabs
        let cut = |id: ElementId| {
            let ElementKind::Shaft(s) = &m.get(id).unwrap().kind else {
                panic!()
            };
            creabim_core::slab::cut_by_shaft(m, s).len()
        };
        assert_eq!(cut(floor), 1);
        assert_eq!(cut(ceiling), 1);
    }

    /// Alt+click picks up an element's parameters (George 2026-11-20):
    /// its tool is taken up and the next one it draws is the same, all but
    /// where it is; a setting changed in the bar since lets it go.
    #[test]
    fn alt_click_picks_up_an_element_and_its_tool_draws_the_next_the_same() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let wall = doc
            .model()
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Wall(_)))
            .unwrap()
            .id;
        doc.edit(wall, "set", |e| {
            if let ElementKind::Wall(w) = &mut e.kind {
                w.thickness = 0.44;
                w.height = 2.45;
                w.base_offset = -0.3;
                w.bearing = Some(true);
                w.fire_partial = true;
            }
            e.reno = Some(creabim_core::reno::Reno::Existing);
        })
        .unwrap();
        let mut state = PlanState::default();
        let msg = crate::pickup::pick_up(&mut state, doc.model(), wall).unwrap();
        assert!(msg.contains("Wall"), "{msg}");
        assert_eq!(state.tool, Tool::Wall);
        assert_eq!(state.wall_thickness, 0.44);
        crate::pickup::sync(&mut doc, &mut state);
        let mut sel = Selection::default();
        let (a, b) = (DVec2::new(0.0, -3.0), DVec2::new(6.0, -3.0));
        plan_click(&mut doc, level, Tool::Wall, a, &mut state, &mut sel).unwrap();
        plan_click(&mut doc, level, Tool::Wall, b, &mut state, &mut sel).unwrap();
        let e = doc.model().get(sel.active.unwrap()).unwrap();
        assert_ne!(e.id, wall);
        let ElementKind::Wall(w) = &e.kind else {
            panic!()
        };
        assert_eq!((w.thickness, w.height, w.base_offset), (0.44, 2.45, -0.3));
        assert!(w.bearing == Some(true) && w.fire_partial);
        assert_eq!(e.reno, Some(creabim_core::reno::Reno::Existing));
        // drawn where clicked, along its location line
        let mid = (w.start + w.end) / 2.0;
        assert!((mid.x - 3.0).abs() < 1e-6, "{mid}");

        // a window: its size and sill, into another wall
        let win = doc
            .model()
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Window))
            .unwrap()
            .id;
        doc.edit(win, "set", |e| {
            if let ElementKind::Opening(o) = &mut e.kind {
                o.width = 1.37;
                o.height = 1.11;
                o.sill = 1.02;
                o.no_inner_sill = true;
            }
        })
        .unwrap();
        crate::pickup::pick_up(&mut state, doc.model(), win).unwrap();
        assert_eq!(state.tool, Tool::Window);
        assert_eq!(state.members.window, [1.37, 1.11, 1.02]);
        crate::pickup::sync(&mut doc, &mut state);
        let mut sel = Selection::default();
        plan_click(
            &mut doc,
            level,
            Tool::Window,
            DVec2::new(5.0, 6.0),
            &mut state,
            &mut sel,
        )
        .unwrap();
        let e = doc.model().get(sel.active.unwrap()).unwrap();
        assert_ne!(e.id, win);
        let ElementKind::Opening(o) = &e.kind else {
            panic!()
        };
        assert_eq!((o.width, o.height, o.sill), (1.37, 1.11, 1.02));
        assert!(o.no_inner_sill);

        // the bar set otherwise: the template goes, the bar rules
        state.members.window[0] = 0.6;
        crate::pickup::sync(&mut doc, &mut state);
        assert!(state.picked.is_none() && doc.pickup().is_none());
        // and another tool lets it go too
        crate::pickup::pick_up(&mut state, doc.model(), wall).unwrap();
        crate::pickup::sync(&mut doc, &mut state);
        assert!(doc.pickup().is_some());
        state.tool = Tool::Slab;
        crate::pickup::sync(&mut doc, &mut state);
        assert!(doc.pickup().is_none());
    }

    /// A dimension's second point locks onto the first point's
    /// horizontal and vertical, as a wall's end does (A7-11).
    #[test]
    fn a_dimension_snaps_on_the_axes_of_its_first_point() {
        let doc = Document::from_model(creabim_core::sample::sample_house());
        let v = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) if matches!(v.kind, ViewKind::Plan { .. }) => Some(v.clone()),
                _ => None,
            })
            .unwrap();
        // far from the house, so nothing else is under the pointer
        let first = DVec2::new(40.0, 40.0);
        let xf = Xf {
            rect: Rect::from_min_size(Pos2::ZERO, Vec2::splat(1000.0)),
            center: first,
            scale: 100.0,
            turn: 0.0,
        };
        let snapper = Snapper::from_drawing(&[], &[]);
        let cfg = snaps::SnapSettings::default();
        for (aim, want) in [
            (DVec2::new(43.0, 40.05), DVec2::new(43.0, 40.0)),
            (DVec2::new(39.96, 37.0), DVec2::new(40.0, 37.0)),
        ] {
            let (_, at, kind, _) = dim_snap_guided(
                &doc,
                &v,
                pane_kind(&v),
                Some(&snapper),
                &cfg,
                &xf,
                xf.to_screen(aim),
                &[],
                Some(first.extend(0.0)),
                &[],
            );
            assert!(
                at.distance(want) < 1e-6,
                "aimed at {aim}, got {at} ({kind:?}), wanted {want}"
            );
        }
    }

    #[test]
    fn a_dimension_attaches_to_a_mass_corner_and_follows_it() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let (view, v) = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) if matches!(v.kind, ViewKind::Plan { .. }) => {
                    Some((e.id, v.clone()))
                }
                _ => None,
            })
            .unwrap();
        let ViewKind::Plan { level, .. } = v.kind else {
            unreachable!()
        };
        let mass = Element::new(
            "Mass",
            ElementKind::FreeMesh(FreeMesh::new(
                Some(level),
                DVec3::new(20.0, 5.0, 0.0),
                EditMesh::cuboid(DVec3::new(2.0, 4.0, 3.0)),
            )),
        );
        let id = mass.id;
        doc.commit(Transaction::new("Add mass").insert(mass))
            .unwrap();
        let drawing = creabim_geom::section::view_drawing(doc.model(), view).unwrap();
        let snapper = Snapper::from_drawing(&drawing.items, &[]);
        let xf = Xf {
            rect: Rect::from_min_size(Pos2::ZERO, Vec2::splat(1000.0)),
            center: DVec2::new(20.0, 5.0),
            scale: 100.0,
            turn: 0.0,
        };
        let cursor = xf.to_screen(DVec2::new(21.03, 6.98));
        let cfg = snaps::SnapSettings::default();
        let (hp, at, kind) = dim_snap(&doc, &v, pane_kind(&v), Some(&snapper), &cfg, &xf, cursor);
        assert_eq!(kind, Some(SnapKind::Endpoint));
        assert!(at.distance(DVec2::new(21.0, 7.0)) < 1e-9);
        assert_eq!(hp.host, Some(id));
        // move the mass: the point goes with it
        doc.edit(id, "Move mass", |e| {
            if let ElementKind::FreeMesh(m) = &mut e.kind {
                m.origin += DVec3::new(1.5, -1.0, 0.0);
            }
        })
        .unwrap();
        let now = annotate::resolve(doc.model(), &v, &hp).unwrap();
        assert!(now.distance(DVec2::new(22.5, 6.0)) < 1e-9, "{now}");
        // with snapping off it is a free point
        let off = cfg.live(true);
        let (hp, ..) = dim_snap(&doc, &v, pane_kind(&v), Some(&snapper), &off, &xf, cursor);
        assert_eq!(hp.host, None);
    }

    #[test]
    fn the_beam_inside_a_wall_is_under_the_pointer_in_a_section_and_first_in_x_ray() {
        let (model, beam) = creabim_core::sample::sample_with_buried_beam();
        let doc = Document::from_model(model);
        let sec = doc
            .model()
            .iter()
            .find(|e| e.name == "Section A")
            .unwrap()
            .id;
        let wall = doc
            .model()
            .iter()
            .find(|e| e.name == "GF Wall 1")
            .unwrap()
            .id;
        let Some(ElementKind::View(v)) = doc.model().get(sec).map(|e| &e.kind) else {
            panic!("Section A is a view")
        };
        let kind = pane_kind(v);
        let drawing = creabim_geom::section::view_drawing(doc.model(), sec).unwrap();
        let mut state = PlanState::default();
        // Section A runs north from y = -5: the wall is 5 m along it; the
        // beam sits 2.3 to 2.6 m up inside it
        let p = DVec2::new(5.0, 2.45);
        let under = under_pointer(&mut state, &doc, sec, kind, &drawing, p, 0.02, 0.1);
        assert_eq!(under.first(), Some(&wall), "a plain click takes the wall");
        assert!(
            under.contains(&beam),
            "the beam is found under it: {under:?}"
        );
        // what a click takes without Tab is what it always took
        assert_eq!(
            hit_test(&drawing.items, p, 0.02, 0.1).or_else(|| ray_pick(&doc, sec, kind, p)),
            Some(wall)
        );
        state.xray.insert(sec);
        let xray = creabim_geom::section::view_drawing_with(doc.model(), sec, true).unwrap();
        let under = under_pointer(&mut state, &doc, sec, kind, &xray, p, 0.02, 0.1);
        assert_eq!(under.first(), Some(&beam), "in X-ray the beam comes first");
        assert!(under.contains(&wall));
    }

    #[test]
    fn what_a_3d_views_crop_box_cuts_away_cannot_be_picked_in_it() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let wall = doc
            .model()
            .iter()
            .find(|e| e.name == "GF Wall 1")
            .unwrap()
            .id;
        let axo = Element::new(
            "Axo",
            ElementKind::View(creabim_core::View::axonometric(45.0, 30.0)),
        );
        let view = axo.id;
        doc.commit(Transaction::new("view").insert(axo)).unwrap();
        assert!(pick_scene(doc.model(), view).iter().any(|s| s.id == wall));
        // a box over the north half of the house: the south wall (y = 0)
        // is cut away
        let b = creabim_core::CropBox::new(
            Some(view),
            DVec3::new(-1.0, 3.0, -1.0),
            DVec3::new(11.0, 7.0, 7.0),
        );
        doc.commit(Transaction::new("crop").insert(Element::new("Box", ElementKind::CropBox(b))))
            .unwrap();
        let scene = pick_scene(doc.model(), view);
        assert!(
            !scene.iter().any(|s| s.id == wall),
            "cut away, not pickable"
        );
        assert!(!scene.is_empty(), "what is inside the box still is");
    }

    #[test]
    fn in_an_elevation_the_slab_behind_a_wall_is_under_the_pointer_too() {
        let doc = Document::from_model(creabim_core::sample::sample_house());
        let named = |n: &str| doc.model().iter().find(|e| e.name == n).unwrap().id;
        let (elev, wall, slab) = (
            named("South Elevation S"),
            named("GF Wall 1"),
            named("FF Slab"),
        );
        let Some(ElementKind::View(v)) = doc.model().get(elev).map(|e| &e.kind) else {
            panic!("the elevation is a view")
        };
        let kind = pane_kind(v);
        let drawing = creabim_geom::section::view_drawing(doc.model(), elev).unwrap();
        let mut state = PlanState::default();
        // the elevation runs east from x = -2: 7 m along is the middle of
        // the south wall; the first floor slab is 2.75 to 3 m up behind it
        let p = DVec2::new(7.0, 2.9);
        let under = under_pointer(&mut state, &doc, elev, kind, &drawing, p, 0.02, 0.1);
        assert_eq!(under.first(), Some(&wall), "a plain click takes the wall");
        assert!(under.contains(&slab), "Tab reaches the slab: {under:?}");
        // and in X-ray the slab, though it holds others too, is still there
        state.xray.insert(elev);
        let xray = creabim_geom::section::view_drawing_with(doc.model(), elev, true).unwrap();
        let under = under_pointer(&mut state, &doc, elev, kind, &xray, p, 0.02, 0.1);
        assert!(under.contains(&slab) && under.contains(&wall));
    }

    #[test]
    fn tag_fixtures_tags_services_fixtures_once_and_leaves_furniture() {
        let mut doc = Document::from_model(creabim_core::sample::furnished_house());
        let plan = doc
            .model()
            .iter()
            .find(|e| e.name == "Ground Floor plan")
            .unwrap()
            .id;
        let n = tag_fixtures(&mut doc, plan).unwrap();
        assert!(
            n > 10,
            "the ground floor has its sockets, switches and lights"
        );
        let model = doc.model();
        for e in model.iter() {
            let ElementKind::Tag(t) = &e.kind else {
                continue;
            };
            if t.view != plan {
                continue;
            }
            let host = model.get(t.host).unwrap();
            if let Some(ty) = creabim_core::objects::type_of(model, host) {
                assert!(ty.category.is_services(), "{} is not a fixture", host.name);
            }
        }
        // a second run finds nothing left to tag
        assert_eq!(tag_fixtures(&mut doc, plan).unwrap(), 0);
    }
}
