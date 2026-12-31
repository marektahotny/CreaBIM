# Site: terrain, hard landscape and planting

The **Site** tools (*Create › Site*) model the ground around the building: the terrain, paved and gravelled areas, and trees and shrubs. Cars and people come from the catalogue.

## Terrain

1. Pick the **Terrain** tool.
2. Set its *Depth* in the tool options.
3. Draw the ground's outline like a slab: `1` Polygon, `2` Rectangle, `3` Fill room or `4` From sketch.

New terrain is flat at its level and covered in *Grass* from the material library. To shape it, add **spot heights** in *Properties*. Click *Add spot height*, then type its X and Y position and its height above the level. The surface runs through every spot height and slopes between them. The outline's corners stay at the terrain's *Top* unless you put a spot height on them, so one spot height in the middle makes a mound and spot heights on the corners tilt the whole site. Set *Contours every* to draw contour lines in plans, for example every 250 mm. Spot heights show in plans as small crosses.

### Terrain from surveyed points

**Terrain from points** on the *Cadastre* tab makes a terrain from a surveyor's file, as PilonDesigner does with `teren.xyz`: XYZ, TXT, PTS, CSV or ASC, a point per line as `x y z` (spaces, tabs, semicolons or commas; a leading point number and header lines are skipped).

- Its outline goes round the outermost points, and the surface passes through every point. A large survey is thinned to about 1500 points on a grid, the one nearest each cell's middle kept.
- Points in **S-JTSK** (Y and X over 50 km) are turned to east and north, and their lower left whole metre comes to the project's origin.
- Heights above sea level (Bpv) come to the project's ±0,000: its *Elevation* in *Project information* when set, else the lowest point's whole metre. The status line says where the origin and ±0,000 are.
- A 3D DXF survey (points, 3D polylines, a TIN of 3D faces) makes one the same way: **Terrain from its heights** in the reference's *Properties*, from the layers shown, where the reference is placed.
- Contours are drawn every 0.25, 0.5 or 1 m, by how much the ground rises. Only the first 40 spot heights are listed in *Properties*.

### Map underlays

**Map underlays** on the *Cadastre* tab opens Pilon Map Downloader's site (mapy.pilondesign.eu) in a window of the app, as PilonDesigner does. Find the place, pick the area and what to take, and send it with the map's **Odoslať do CreaBIM** button (the app answers the map as Revit's Pilon Map Link does). The site plan, the orthophoto and the terrain come into the plan that is open, and the project is placed in S-JTSK, as with a map package below. The files are kept in a folder beside the project's file.

The app listens for the map on this computer only, and answers the map's own site only.

**Parcel numbers from the cadastre** (*Cadastre › Map underlays*) asks the cadastre's public service for the numbers of the parcels the map leaves without one, for the long profiles. Only the parcels' coordinates are sent, and only when you click it. When a long profile is made and numbers are missing, CreaBIM asks whether to get them.

### A map package

**Map package** on the *Cadastre* tab puts in a ZIP from Pilon Map Downloader, as PilonDesigner does: pick the ZIP with a plan open, and its files are unpacked into a folder of the same name beside it.

- `situacia.dxf` (the cadastre, buildings, networks and contours) becomes a reference in the plan, in metres, where the map puts it.
- `ortofoto.jpg` with its world file `ortofoto.jgw` becomes a picture reference under the model, placed and sized by the world file. The terrain's fill covers it in the plan: untick *Terrain* under the view's categories to see it.
- `teren.xyz` becomes a terrain, as with **Terrain from points**, its heights to the project's ±0,000.
- `bod_pociatku.txt` gives where the project's origin is in S-JTSK (shown in *Project information* as **S-JTSK origin**) and its ±0,000 above sea level (Bpv), which becomes the project's *Elevation* when it has none yet.

When the package has both local and S-JTSK files, the local ones are taken; S-JTSK ones are brought to the origin from `bod_pociatku.txt`. Putting a package in again adds its references and terrain again: remove the old ones.

### Earthworks

**Earthworks** on the *Cadastre* tab holds the tools in the order the work is done. Each is drawn as an outline, like a slab, in the excavation plan.

1. **Building pit** only digs. Draw the outline of its bottom, set the bottom above the level and the slopes 1:n; the sides slope up to the ground. Where the ground is lower than the bottom it does nothing. Plans draw its bottom, the slopes' top edge dashed and hachures down the slopes.
2. Draw the footings and the slab.
3. **Ground levelling** sets the ground at a height. It cuts what is higher and fills what is lower, and fills the pits it reaches into whole. Draw its outline with the house in it. For places at other heights draw more of them.

In *Properties* of ground levelling:

- **Fill round the house**: layers from the top down, each its material and thickness. The lowest one runs down to the ground or the pit's bottom.
- **Fill under the floor**: layers from the underside of the slab down. With none, the ones round the house are taken.
- **Fill up to › The original ground**: only fills the pits again; the terrain stays as it was.
- The slopes and the topsoil stripped first.

Sections and the 3D view show each layer in its material. A pit from an older project keeps the back-fill set on it, but it never rises above the ground.

**Schedule of earthworks** takes off topsoil, the levelling's cut, the pit, trenches under strip footings and shafts under pad footings, moving the spoil, back-fill of the pits, fill above the original ground and the surplus to a tip, each with its KROS/Cenkros code as a guide, and the fills by layer and material. A pit is taken as filled only where it is filled in the drawing. *Copy for a spreadsheet* copies it with semicolons, for Excel or Cenkros.

**Excavation drawing** opens the plan of excavations and completes it. The plan leaves the building out and draws what is dug: the pit with its slopes, and a trench under each strip footing and a shaft under each pad, taken from the footings, so they follow them. Where a pit is as deep as the footings, nothing is left to dig for them. What is dug to one level is one figure with a number and its bottom's level in a box: a pit from 1, the trenches and shafts in it from 10 (without a pit the trenches are numbered from 1). A dash and two dots show the outside of the bearing outer walls. The menu item adds dimensions, the figures' numbers, the original ground (PT) at the corners, the pit's slopes, a vertical section of the excavations and a legend with the volume of each figure; put the plan, the section and *Legend of excavations* on a sheet yourself. The section's line is marked in this plan only. Each mark is moved, changed or deleted like any other. What the plan already has is not added twice; to have the dimensions made again, delete the old ones and pick the item again. Trenches have vertical walls along the footings, without working space or shoring.

## Hard landscape

**Hard landscape** areas are slab-like layers on the ground, each with its own material and surface pattern.

1. Pick the **Hard landscape** tool.
2. In the tool options, pick what to draw:
   - **Paving**: 600 × 400 concrete flags.
   - **Driveway**: block paving laid in stretcher bond.
   - **Gravel**: stippled.
   - **Decking**: boards.
   - **Asphalt**: no pattern.
3. Draw the area's outline like a slab.

The picks are only starting points. In *Properties*, change the area's *Top*, *Depth* and **Pattern**:

- **Units**: their length, width, staggered courses and angle.
- **Lines**: their spacing and angle.
- **Stipple**: its spacing.

Plans draw the pattern over the area, and 3D shows the area in its material. An area drawn inside flat terrain sits flush: the ground leaves room for it.

An area counts in the plot's figures only where it lies on a parcel the building stands on, so parking drawn on another parcel is left out. *Properties* say which parcels it lies on. **Counts in the plot** in its *Properties* sets this by hand. It needs the map package's parcels: without them every area counts.

## Existing buildings

Two tools on the *Cadastre* tab outline buildings that stand there already, like a slab:

- **Existing building on the plot**: a heavy outline. What of it stands on the plot's parcels counts in the built-up area and its index; what stands on another parcel is only drawn.
- **Existing building next door**: a thin outline with a light hatch. It counts nowhere.

Both are in the site plan's legend. *Properties* change the pen, line type, colour and hatch, and which of the two it is. A house already modelled as a [mass](masses) is switched the same way under **In the site plan**.

## Planting

1. Pick the **Planting** tool.
2. In the tool options, pick a **Tree**, **Conifer**, **Palm** or **Shrub**, and its *Canopy* (the spread of its crown) and *Height*.
3. Click to plant. Keep clicking to plant more.

In plan, each plant is a symbol as wide as its canopy: a scalloped crown with its trunk for a tree, a ringed star for a conifer, fronds for a palm, a smaller scalloped outline for a shrub. In 3D, sections and elevations it is a simple form: a trunk under a round crown, a cone, a tall trunk with a head of fronds, or a low mound. Give it a material to change the colour of its crown.

## Cars and people

*Create › Site › Cars and people…* opens the [Catalogue](furniture) at **Entourage**: a car, a person and a child, for scale. Place them like any other object.

## Reshaping

Terrain and hard landscape areas have the same grips as a slab: drag a corner or an edge, and open them in [Edit mode](edit-mode) (`Enter`) to add or remove corners or change an area's holes. Move plants with the [Move](move) tool.

## Exchange and visibility

Terrain exports to IFC as *IfcGeographicElement* (TERRAIN), plants as *IfcGeographicElement*, and hard landscape as *IfcCivilElement*. The IFCX format reads them back as the same editable elements. Views can hide them through the *Terrain and hard landscape* and *Planting* categories (see [Visibility](visibility)).
