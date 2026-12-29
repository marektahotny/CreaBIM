# Doors and windows

Doors and windows are hosted by a wall: they cut their opening in it and move with it.

## Placing them

Pick the **Door** or **Window** tool and click on a wall, in a plan, a section, an elevation or 3D. Pick a **Type** in the tool options to place a door or window of that type, or type its **Width**, **Height** and **Sill** there before you click (typing a size drops the type, as a wall's thickness does). The same settings are in the **Next element** tab of *Properties*.

Before you click, a **ghost** shows exactly what lands: the frame and the cut through the whole wall, in plans and in 3D. Off a wall, it says *Move onto a wall*. A door or window stays inside its wall's clear length: it stops at a wall joined at the corner instead of cutting into it.

## Changing them

Select one, then:

- set its *Width*, *Height* and *Sill* (the height of its bottom edge above the wall's base) in *Properties*;
- drag it along its wall to move it (it stays in the wall);
- drag its jamb handles to widen it, or its head and sill handles to change its height, in a plan or in 3D;
- pick a material, and its frame: *Frame width* and *Frame depth*, and for windows *Panes across* and *Panes up*.

## Arches, triangles and other heads

*Head shape* in *Properties* sets how a door, a window or a bare opening ends at the top: straight, a segmental, semicircular, elliptical or pointed arch, a triangle, cut or rounded corners, a sloping head, or the whole opening round (windows and bare openings). Under it is how far the head rises above where the sides end (or the corners' radius); left alone, it follows the width. The height of the opening is always measured to its very top.

The wall, the frame, the glass, the leaf, the reveals, the elevations, the list of windows and doors, the areas and the IFC export all follow the shape. The same choice is in the tool options before you place an opening, in a door or window type, and in the window and door editor. A lintel over it stays straight, above the top of the opening.

## Garage doors

*Kind of door* turns a door into a garage door, in the *Door* tool's options before you place it or in *Properties* afterwards: sectional, roller, up-and-over, or side-sliding to the left or right. *Ordinary door* turns it back. A new one is 2500 × 2125 mm; type any other width and height.

- **Panels**: ribbed, flat, grooved, or with windows in the top panel, and how many there are.
- **Sectional**: a standard, low-headroom or high-lift track, and a *Wicket door* for people, with its width and place seen from inside.
- **Roller**: the box inside or outside. **Up-and-over**: with a canopy left outside, or retractable.
- **Room over the opening, into the garage, beside the opening**: what the door needs around it. The numbers are for guidance, by the kind of door; type those from the maker's data sheet over them. The tracks and the box are built to them.

The garage is on the side the door faces: flip it with `Space`. A plan draws the closed door, and with the thin dash and two dots what is above the cut: the tracks and the open door, or the roller's box. Side-sliding doors show the way they run. The door list names the kind, the finish and the room needed.

## Sliding doors

*Kind of door* in the *Door* tool's options, or *Opens by* in *Properties* afterwards, makes a door slide: **along the wall** on a rail in front of it, or **into a pocket** built into the wall. *Turning on hinges* turns it back. *Two leaves* parts the door from the middle to both sides.

- **Width and height** are those of the clear passage. The leaf, the opening and the pocket's rough opening follow, and *Properties* shows them.
- **Pocket**: for masonry or for drywall, 100 mm deep for a finished wall from 125 mm, or 75 mm for one from 100 mm. *Off the wall's middle* moves it across a thicker wall. A warning shows when the wall is too thin, too short, or another opening is in the way.
- **Along the wall**: *Leaf wider by* is how much the leaf laps over the passage, both sides together.

`Shift+Space` turns the way the leaf slides; `Space` turns the side of the wall a leaf along it is on. A plan draws the closed leaf, the open one dashed, and an arrow the way it goes. Sliding leaves of windows have the same arrow. The pocket is hollow in plans, sections and 3D, a lintel spans its whole rough opening, the take-off counts it under *Door pockets*, and the door list gives its sizes.

## Flip, hand and swing

A door has a **hand** (which jamb the hinges are on) and a **swing** (which side it opens to). *Properties* reads, for example, *Hung right, in*.

- `Space`, or *Flip › Swing* in *Properties*, flips the swing.
- `Shift+Space`, or *Flip › Hand*, flips the hand. *Hung* reads the result, such as *left, in*.
- A window flips inside and outside with `Space`, or *Flip inside / outside* in *Properties*.

![A selected door, with Hung and its Hand and Swing flips in Properties](img/door-flip.jpg)

## Tags and schedules

The **Tag** tool labels a door or window with its mark (D01, O-01). *Tag all* (`Shift+T`), or *Tag openings* in the view's header, tags all of them in the view at once. A door or window schedule lists them all, and you can edit sizes in the table. See [Tags](tags) and [Schedules](schedules).

## Holes with nothing in them

For a bare hole in a wall, use the **Wall opening** tool. See [Holes, wall openings and shafts](holes).
