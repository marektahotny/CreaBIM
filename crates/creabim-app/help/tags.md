# Tags

A **tag** is a label that reads from the element it points at: a door's [mark](marks) (D01), a window's (O-01), a wall's material and thickness, a roof's thickness and pitch, a column's profile, a beam's size, a piece of furniture's or a fixture's type mark (E01 for a socket type, L01 for a light). Change the element, and its tag changes.

## Tagging

1. Pick the **Tag** tool.
2. Click any element: a door, a wall, a roof, a beam, a chimney, a footing, a pipe, a valve, a gutter, a paved area, a piece of furniture...
3. Click where its tag goes.

With nothing selected, `T` picks the Tag tool.

**Tag all** (*Annotate* tab, `Shift+T`) tags every door, window, fixture and room in the view in front that has no tag yet. **Tag openings** in a view's header tags the doors and windows alone, and **Tag fixtures** every socket, switch, light, drain, radiator and other services fixture on its level; tag furniture and sanitary ware one by one.

## What a tag describes

**Shows** in the tool options picks what new tags describe: the element's ID (its mark), name, type or product, material, build-up, size, flue, thickness, width, height, length, area, volume, weight, slope, storey, top and bottom edge, a pipe's axis, system and insulation, the U-value, the fire resistance. Pick one or more; the tag writes a line for each, the ID first. An element without one of them leaves it out.

A placed tag's *Properties* list what its element has, each with its value: tick what the tag shows, and move a line up with its arrow. An element with no ID yet gets one there in **Element ID**, the same mark as in the element's own *Properties*. Nothing ticked, the tag reads the element's usual text. **Show the same on similar tags** gives every tag of the same kind of element in the view the same lines.

The values are read from the model, so they change with it. Areas and volumes come from the element's own sizes; where these do not give the exact figure (a wall under a sloped roof), the tag does not offer them.

## Tags in the legend of materials

A tag placed in a drawing also goes into the legend of materials on that drawing's sheet: the tag as it is drawn, with a description beside it. In the tag's *Properties*, under **Legend of materials**, switch it on or off, write a description of your own, and tick which of the element's parameters follow it. With neither, the legend writes the element's usual description. Tags that read the same on the same kind of element are one row, so a change holds for all of them.

Tags of doors, windows, sheet-metal work, lintels, ring beams and roof timbers have lists of their own and stay out of the legend until you switch them on. The legend's own *Properties* list the tags beside it: untick one to leave it out, or click its description to select the tag.

## Material tags

**Reads** in the tool options chooses what a tag says: **Mark** (the element's mark, or its size) or **Material**. A material tag reads its element's material, or for a layered wall, slab or roof its layers, one line each with its thickness, outside to inside. It follows the model when the build-up changes. A placed tag's *Properties* switch it either way.

An object's mark belongs to its type, so every double socket reads the same mark. Marks start with a letter for the category: E electrical, L lighting, P plumbing, M heating and ventilation, S sanitary ware, K kitchen, F furniture. They are numbered in type name order. The [furniture and fixture schedules](schedules) show the same marks.

## Moving and styling

- Drag a tag to move it. It moves with its element too.
- Select a tag to see the grips on its leader: drag the square one to point the leader at another spot, and the round one to bend the leader at an elbow. **Straighten the leader** and **Leader back to the centre** in *Properties* undo them.
- **Leader end** in *Properties* puts an arrow, a dot or another end on the leader; *Style's* leaves it to the tag's style, which draws a plain line unless it sets a leader end.
- Pick a **Style** in the tool options for new tags, or change a tag's style in *Properties*. A style sets the tag's shape (circle, hexagon and others), text and colour. See [Annotation styles](styles).

An element with a typed [mark](marks) shows that mark in its tags, whatever kind it is: a wall marked WT1 reads WT1 instead of its thickness.

Deleting an element deletes its tags.
