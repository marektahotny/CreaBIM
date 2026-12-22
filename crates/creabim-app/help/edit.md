# Copy, paste, delete and undo

## Undo and redo

Every change can be undone: `Ctrl+Z` undoes, `Ctrl+Y` (or `Ctrl+Shift+Z`) redoes. The *Edit* menu says what will be undone ("Undo Move wall"). A drag, a move or a change to a value is one step. The history is saved in the project file, so it is still there after you reopen it.

## Copy, cut and paste

- `Ctrl+C` copies the selection, `Ctrl+X` cuts it, and `Ctrl+V` pastes it back in the same place. Walls keep their doors and windows.
- Then press `M` or `G` to move the pasted copy where it belongs.
- The copy is text, so you can paste it into a second CreaBIM window.

`Shift+D` (duplicate) copies and starts moving the copy in one go. In Move, `Ctrl` leaves a copy behind at each click.

## Detach an element from what made it {#detach}

A railing along a stair, a profile swept along a wall, the insulation and render round a column or beam and a dormer are shaped by the element they were made from. To shape one yourself, select it and press *Detach element* in *Properties*.

- It stays exactly where it is, with the same sizes. From then on you edit it by its grips and in *Properties*, like any other element, and a change of the stair, wall, column or main roof no longer changes it.
- It keeps its level, so it moves with its storey.
- *Properties* says that it is detached. *Follow again* restores the link; changes made by hand to its position and size are then lost.
- A **dormer** becomes ordinary walls and a roof, so its cheeks need not be alike. The dormer itself keeps the opening in the main roof: drag its corners to change it. A cheek still ends on the main roof, as any wall attached to a roof; take the roof off in the wall's *Properties* to give it a base of its own.
- On a column or beam, *Detach element* beside *Insulation* detaches all its boards at once.

Some elements keep part of their link to what they hang on:

- A **downpipe** detached from its facade goes its own way down from its gutter. Drag its points in a section, an elevation or 3D, or set its offsets in *Properties*; *Add an offset* puts two more elbows in. *Onto a roof below* ends it over a terrace or a lower roof, whose gutter then counts its water too. *Manage › Model checks › Check downpipes* selects those that run through the building; *Properties* then offers to lead one round it or to end it on the roof below.
- A **soffit** under an overhang keeps its outline and heights when the roof changes. Drag its corners, or press `Tab` to add and remove points.
- A **roof truss** keeps its members as they are laid out. Drag their ends in a section, an elevation or 3D; a web's end goes onto the chord or node near it. *Properties* lists the members, takes their sizes, and adds and removes them. The support reactions and the weight are worked out from the members it has.
- **Fittings** on a pipe are chosen at each of its ends: *Choose by hand* in *Properties*, then from the maker's list or typed. The schedules, the take-off and the plan have those.

*Manage › Model checks › Elements edited by hand* lists every detached element. Click a name to show it, or make it follow again from there.

## Shape a wall, roof or stair by its points {#own-shape}

Try this before a free form: the element keeps its sizes, layers, joins and calculations, and only the shape you need becomes yours.

- **Wall**: *Own outline of the top* and *Own outline of the base* in *Properties* give a straight wall points along its top or base: a gable, a slant, a broken line, steps. Drag them in a section, an elevation or 3D, or type where along the wall and how high each lies. *Lean* tips the whole wall; *Inner face* tips that face alone, so the wall gets thinner or thicker upwards. Its core tapers and the layers keep their thickness.
- **Roof**: *Own planes* makes each slope a plane of its own. Pick one and set its low edge, pitch and direction, or cut it in two and lift one half. Drag its middle up or down, its corners in plan. *Join* moves shared corners to where the planes really meet.
- **Stair**: *Own steps* gives every step and landing its own outline; drag the corners in plan or 3D, add corners, split or remove steps. The risers go on sharing the rise equally.
- **Stair from lines**: draw the front edge of each step as a line, select the lines and pick *Stair from these lines* in the right-click menu. Then mark the landings in *Properties*.

Switch the setting off, and the shape follows from the element's sizes again.

## Turn an element into a free form {#freeform}

What sizes can't describe, such as a gable wall with a broken top, a roof plane at another height or a stair with an irregular landing, is shaped by hand. Select a wall, slab, roof, stair, column or beam and press *Turn into a free form* in *Properties*. It works on several picked elements at once.

- The element looks as before. It keeps its name, type, build-up, material, level and IFC class, its doors, windows and holes, and its place in schedules and calculations.
- `Tab` opens Edit mode. Drag the body's points, edges and faces. In a section or elevation they also go up and down, and a point moves together with the one hidden behind it.
- Right-click an edge for *Add point here*, right-click a point for *Remove point*.
- It moves with its level. *Top follows* ties its top to a level above: when that level moves, so does the top. Otherwise the body keeps its own height.
- **Calculation data** say what the calculations take. The area and volume are measured on the body. When its thickness no longer matches its build-up, type the thickness, U and self-weight (or the cross-section of a column or beam). Until then the calculations take the original element's values and warn about it.
- *Original shape* returns the shape its sizes give; what was changed by hand is then lost.

*Manage › Model checks › Elements edited by hand* lists the free forms too, with the data they lack.

## Split

**Split** cuts an element in two along a line you choose, where [Divide](divide) cuts it into even parts.

1. Select what to cut: walls, slabs, parts, sketches or masses.
2. Right-click it and pick **Split…** (at the top of the menu), use *Edit › Split…*, or the Split button beside Duplicate.
3. Click a guide, a line or an edge to cut along, or click two points. The drawing snaps work while you pick them. A red see-through cutting plane shows where it cuts, in every view.
4. Click the side to keep selected.

Walls are cut where their line crosses the plane. Slabs, parts drawn from a plan and closed sketches are cut into the outlines on each side (a cut across both arms of a U gives three). An open sketch is cut at every crossing, and a mass by the plane. A split is one undo step; `Esc` leaves.

## Delete

`Del` deletes what is selected. Things that belong to it go too: a wall's doors and windows, an element's tags and attached dimensions. The *Delete* button in *Properties* counts them ("Delete (and 2 attached)"). `Ctrl+Z` brings everything back.

## Hide and show

To get something out of the way for a moment:

- `H` hides the selection, in 3D and the 2D views.
- `Shift+H` shows only the selection.
- `Alt+H` shows everything again.

This is for working only: sheets and exports still show everything, and hidden elements come back when you reopen the project. To leave things out of a view for good, use [visibility](visibility).
